//! YAML-facing types, deserialized with source locations.
//!
//! Rules imposed by serde-saphyr to keep locations (see the parsing spike
//! of issue #2): no `#[serde(tag)]`, `#[serde(untagged)]` or
//! `#[serde(flatten)]`, which buffer the content and lose every span.
//! Elements are dispatched on `kind` in a first pass ([`KindOnly`]), then
//! deserialized into their concrete type. Values that take several shapes
//! have a hand-written `Deserialize` and `JsonSchema`.

use std::borrow::Cow;
use std::fmt;
use std::marker::PhantomData;

use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::Deserialize;
use serde::de::{self, IgnoredAny, MapAccess, Visitor, value::MapAccessDeserializer};
use serde_saphyr::Spanned;

/// Pattern of an element id, in the JSON Schema.
const ID_PATTERN: &str = "^[a-z0-9-]+$";
/// Pattern of a reference (`id` or `alias:id`), in the JSON Schema.
const REFERENCE_PATTERN: &str = "^([a-z0-9-]+:)?[a-z0-9-]+$";

pub(crate) type Ref = Spanned<String>;

/// First pass: only reads `kind`, ignores every other field.
#[derive(Debug, Deserialize)]
pub(crate) struct KindOnly {
    pub(crate) kind: Spanned<String>,
}

/// First pass on the manifest: only reads the format version.
#[derive(Debug, Deserialize)]
pub(crate) struct VersionOnly {
    pub(crate) vogon: Option<Spanned<u64>>,
}

// ---------------------------------------------------------------------------
// Schema helpers

fn id_schema(_: &mut SchemaGenerator) -> Schema {
    json_schema!({ "type": "string", "pattern": ID_PATTERN })
}

fn reference_schema(_: &mut SchemaGenerator) -> Schema {
    json_schema!({ "type": "string", "pattern": REFERENCE_PATTERN })
}

fn references_schema(_: &mut SchemaGenerator) -> Schema {
    json_schema!({
        "type": "array",
        "items": { "type": "string", "pattern": REFERENCE_PATTERN }
    })
}

fn ids_schema(_: &mut SchemaGenerator) -> Schema {
    json_schema!({
        "type": "array",
        "items": { "type": "string", "pattern": ID_PATTERN }
    })
}

/// Optional fields of the process are `Option`s with `#[serde(default)]`;
/// `null` is not a valid value for them, so the schema must not suggest it.
fn drop_null_defaults(schema: &mut Schema) {
    let Some(properties) = schema
        .get_mut("properties")
        .and_then(serde_json::Value::as_object_mut)
    else {
        return;
    };
    for property in properties.values_mut() {
        if let Some(property) = property.as_object_mut()
            && property.get("default") == Some(&serde_json::Value::Null)
        {
            property.remove("default");
        }
    }
}

macro_rules! kind_schema {
    ($name:ident, $kind:literal) => {
        fn $name(_: &mut SchemaGenerator) -> Schema {
            json_schema!({ "const": $kind })
        }
    };
}

kind_schema!(role_kind, "role");
kind_schema!(work_product_kind, "work_product");
kind_schema!(guidance_kind, "guidance");
kind_schema!(task_kind, "task");
kind_schema!(activity_kind, "activity");
kind_schema!(process_kind, "process");

// ---------------------------------------------------------------------------
// Scalars

/// Lifecycle status.
#[derive(Debug, Clone, Copy, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(rename = "Status")]
pub(crate) enum RawStatus {
    Draft,
    Review,
    Approved,
    Deprecated,
}

/// Type of guidance.
#[derive(Debug, Clone, Copy, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(rename = "GuidanceType")]
pub(crate) enum RawGuidanceType {
    Template,
    Checklist,
    Example,
    Guideline,
}

/// Informative level of an activity.
#[derive(Debug, Clone, Copy, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
#[schemars(rename = "ActivityLevel")]
pub(crate) enum RawActivityLevel {
    Phase,
    Activity,
}

/// Responsibility model.
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum RawResponsibilityModel {
    Rasic,
    Raci,
}

/// Level of a warning in the `lints` section.
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum RawLintLevel {
    Allow,
    Warn,
    Deny,
}

// ---------------------------------------------------------------------------
// Description: inline text or `{ file: <path> }`

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawDescriptionFile {
    file: Spanned<String>,
}

/// Inline text, or a Markdown file relative to the element file.
#[derive(Debug)]
pub(crate) enum RawDescription {
    Inline(String),
    File(Spanned<String>),
}

impl<'de> Deserialize<'de> for RawDescription {
    fn deserialize<D: de::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct DescriptionVisitor;

        impl<'de> Visitor<'de> for DescriptionVisitor {
            type Value = RawDescription;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("a string or a map with a `file` key")
            }

            fn visit_str<E: de::Error>(self, value: &str) -> Result<Self::Value, E> {
                Ok(RawDescription::Inline(value.to_owned()))
            }

            fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<Self::Value, A::Error> {
                RawDescriptionFile::deserialize(MapAccessDeserializer::new(map))
                    .map(|d| RawDescription::File(d.file))
            }
        }

        deserializer.deserialize_any(DescriptionVisitor)
    }
}

impl JsonSchema for RawDescription {
    fn schema_name() -> Cow<'static, str> {
        "Description".into()
    }

    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        json_schema!({
            "description": "Inline text, or a Markdown file relative to the element file.",
            "oneOf": [
                { "type": "string" },
                {
                    "type": "object",
                    "properties": { "file": { "type": "string" } },
                    "required": ["file"],
                    "additionalProperties": false
                }
            ]
        })
    }
}

// ---------------------------------------------------------------------------
// Ordered map with located keys

/// A YAML mapping read in order, keeping the location of every key.
#[derive(Debug)]
pub(crate) struct Entries<V>(pub(crate) Vec<(Spanned<String>, V)>);

impl<V> Default for Entries<V> {
    fn default() -> Self {
        Self(Vec::new())
    }
}

impl<'de, V: Deserialize<'de>> Deserialize<'de> for Entries<V> {
    fn deserialize<D: de::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct EntriesVisitor<V>(PhantomData<V>);

        impl<'de, V: Deserialize<'de>> Visitor<'de> for EntriesVisitor<V> {
            type Value = Entries<V>;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("a map")
            }

            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
                let mut entries = Vec::new();
                while let Some(entry) = map.next_entry()? {
                    entries.push(entry);
                }
                Ok(Entries(entries))
            }
        }

        deserializer.deserialize_map(EntriesVisitor(PhantomData))
    }
}

// ---------------------------------------------------------------------------
// Manifest

/// A dependency on another workspace.
/// Output format of `vogon build`.
#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum RawFormat {
    Markdown,
}

/// `build` section of the manifest.
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RawBuild {
    pub(crate) format: Option<RawFormat>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RawDependency {
    pub(crate) path: Spanned<String>,
}

/// `vogon.yaml`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RawManifest {
    pub(crate) vogon: Spanned<u64>,
    pub(crate) name: String,
    pub(crate) responsibility_model: RawResponsibilityModel,
    pub(crate) sources: Vec<Spanned<String>>,
    #[serde(default)]
    pub(crate) dependencies: Entries<RawDependency>,
    #[serde(default)]
    pub(crate) lints: Entries<RawLintLevel>,
    #[serde(default)]
    pub(crate) build: RawBuild,
}

// ---------------------------------------------------------------------------
// Elements

/// A set of responsibilities held by a person or a team.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(title = "Role")]
#[schemars(rename = "Role")]
pub(crate) struct RawRole {
    #[serde(rename = "kind")]
    #[schemars(schema_with = "role_kind")]
    _kind: IgnoredAny,
    /// Unique identifier in the workspace.
    #[schemars(schema_with = "id_schema")]
    pub(crate) id: Spanned<String>,
    /// Human-readable name.
    pub(crate) name: String,
    /// Lifecycle status.
    pub(crate) status: RawStatus,
    /// Inline text, or a Markdown file relative to the element file.
    pub(crate) description: RawDescription,
    /// Free tags.
    #[serde(default)]
    pub(crate) tags: Vec<String>,
}

/// Something a task consumes or produces.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(title = "Work product")]
#[schemars(rename = "WorkProduct")]
pub(crate) struct RawWorkProduct {
    #[serde(rename = "kind")]
    #[schemars(schema_with = "work_product_kind")]
    _kind: IgnoredAny,
    /// Unique identifier in the workspace.
    #[schemars(schema_with = "id_schema")]
    pub(crate) id: Spanned<String>,
    /// Human-readable name.
    pub(crate) name: String,
    /// Lifecycle status.
    pub(crate) status: RawStatus,
    /// Inline text, or a Markdown file relative to the element file.
    pub(crate) description: RawDescription,
    /// Free tags.
    #[serde(default)]
    pub(crate) tags: Vec<String>,
    /// Role owning the work product.
    #[schemars(schema_with = "reference_schema")]
    pub(crate) owner: Ref,
    /// Supporting guidance.
    #[serde(default)]
    #[schemars(schema_with = "references_schema")]
    pub(crate) guidance: Vec<Ref>,
}

/// Supporting material: template, checklist, example or guideline.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(title = "Guidance")]
#[schemars(rename = "Guidance")]
pub(crate) struct RawGuidance {
    #[serde(rename = "kind")]
    #[schemars(schema_with = "guidance_kind")]
    _kind: IgnoredAny,
    /// Unique identifier in the workspace.
    #[schemars(schema_with = "id_schema")]
    pub(crate) id: Spanned<String>,
    /// Human-readable name.
    pub(crate) name: String,
    /// Lifecycle status.
    pub(crate) status: RawStatus,
    /// Inline text, or a Markdown file relative to the element file.
    pub(crate) description: RawDescription,
    /// Free tags.
    #[serde(default)]
    pub(crate) tags: Vec<String>,
    /// Type of material.
    pub(crate) guidance_type: RawGuidanceType,
}

/// A feedback or rework link to an upstream task.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(rename = "BackwardLink")]
pub(crate) struct RawBackwardLink {
    /// Upstream task.
    #[schemars(schema_with = "reference_schema")]
    pub(crate) to: Ref,
    /// When the link is taken.
    pub(crate) condition: String,
}

/// Roles involved in a task.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(rename = "Responsibilities")]
pub(crate) struct RawResponsibilities {
    /// Roles doing the work.
    #[schemars(schema_with = "references_schema")]
    pub(crate) responsible: Vec<Ref>,
    /// The single role answerable for the work.
    #[schemars(schema_with = "reference_schema")]
    pub(crate) accountable: Ref,
    /// Roles helping the responsible roles (RASIC only).
    #[serde(default)]
    #[schemars(schema_with = "references_schema")]
    pub(crate) support: Vec<Ref>,
    /// Roles whose opinion is sought.
    #[serde(default)]
    #[schemars(schema_with = "references_schema")]
    pub(crate) consulted: Vec<Ref>,
    /// Roles kept informed.
    #[serde(default)]
    #[schemars(schema_with = "references_schema")]
    pub(crate) informed: Vec<Ref>,
}

/// A unit of work, performed by roles, consuming and producing work products.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(title = "Task")]
#[schemars(rename = "Task")]
pub(crate) struct RawTask {
    #[serde(rename = "kind")]
    #[schemars(schema_with = "task_kind")]
    _kind: IgnoredAny,
    /// Unique identifier in the workspace.
    #[schemars(schema_with = "id_schema")]
    pub(crate) id: Spanned<String>,
    /// Human-readable name.
    pub(crate) name: String,
    /// Lifecycle status.
    pub(crate) status: RawStatus,
    /// Inline text, or a Markdown file relative to the element file.
    pub(crate) description: RawDescription,
    /// Free tags.
    #[serde(default)]
    pub(crate) tags: Vec<String>,
    /// Work products consumed.
    #[schemars(schema_with = "references_schema")]
    pub(crate) inputs: Vec<Ref>,
    /// Work products produced.
    #[schemars(schema_with = "references_schema")]
    pub(crate) outputs: Vec<Ref>,
    /// Conditions to start the task.
    pub(crate) entry_criteria: Vec<String>,
    /// Conditions to finish the task.
    pub(crate) exit_criteria: Vec<String>,
    /// Sibling elements that must be done first.
    #[schemars(schema_with = "references_schema")]
    pub(crate) after: Vec<Ref>,
    /// Information flowing back to upstream tasks.
    pub(crate) feedback: Vec<RawBackwardLink>,
    /// Upstream tasks to perform again.
    pub(crate) rework: Vec<RawBackwardLink>,
    /// Roles involved.
    pub(crate) responsibilities: RawResponsibilities,
    /// Supporting guidance.
    #[schemars(schema_with = "references_schema")]
    pub(crate) guidance: Vec<Ref>,
}

/// A group of tasks and activities. A phase is an activity marked as such.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(title = "Activity")]
#[schemars(rename = "Activity")]
pub(crate) struct RawActivity {
    #[serde(rename = "kind")]
    #[schemars(schema_with = "activity_kind")]
    _kind: IgnoredAny,
    /// Unique identifier in the workspace.
    #[schemars(schema_with = "id_schema")]
    pub(crate) id: Spanned<String>,
    /// Human-readable name.
    pub(crate) name: String,
    /// Lifecycle status.
    pub(crate) status: RawStatus,
    /// Inline text, or a Markdown file relative to the element file.
    pub(crate) description: RawDescription,
    /// Free tags.
    #[serde(default)]
    pub(crate) tags: Vec<String>,
    /// Informative level.
    pub(crate) level: RawActivityLevel,
    /// Children, in display order: elements of this workspace.
    #[schemars(schema_with = "ids_schema")]
    pub(crate) contains: Vec<Ref>,
    /// Sibling elements that must be done first.
    #[schemars(schema_with = "references_schema")]
    pub(crate) after: Vec<Ref>,
}

/// The top-level element: a tree of activities and tasks, owned by a role.
/// It either contains its tree, or extends another process.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(
    title = "Process",
    transform = drop_null_defaults,
    extend(
        "oneOf" = [{ "required": ["contains"] }, { "required": ["extends", "tailoring"] }],
        "dependentRequired" = { "extends": ["tailoring"], "tailoring": ["extends"] }
    )
)]
#[schemars(rename = "Process")]
pub(crate) struct RawProcess {
    #[serde(rename = "kind")]
    #[schemars(schema_with = "process_kind")]
    _kind: IgnoredAny,
    /// Unique identifier in the workspace.
    #[schemars(schema_with = "id_schema")]
    pub(crate) id: Spanned<String>,
    /// Human-readable name.
    pub(crate) name: String,
    /// Lifecycle status.
    pub(crate) status: RawStatus,
    /// Inline text, or a Markdown file relative to the element file.
    pub(crate) description: RawDescription,
    /// Free tags.
    #[serde(default)]
    pub(crate) tags: Vec<String>,
    /// Role owning the process.
    #[schemars(schema_with = "reference_schema")]
    pub(crate) owner: Ref,
    /// Children, in display order: elements of this workspace.
    #[serde(default)]
    #[schemars(schema_with = "ids_schema")]
    pub(crate) contains: Option<Spanned<Vec<Ref>>>,
    /// Base process.
    #[serde(default)]
    #[schemars(schema_with = "reference_schema")]
    pub(crate) extends: Option<Ref>,
    /// Operations applied to the base process, in order.
    #[serde(default)]
    #[schemars(with = "Vec<RawTailoringOperation>")]
    pub(crate) tailoring: Option<Spanned<Vec<Spanned<RawTailoringOperation>>>>,
}

// ---------------------------------------------------------------------------
// Tailoring

/// Place of an element added by tailoring.
#[derive(Debug)]
pub(crate) enum RawPosition {
    First,
    Last,
    Before(Ref),
    Following(Ref),
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawRelativePosition {
    before: Option<Ref>,
    following: Option<Ref>,
}

impl<'de> Deserialize<'de> for RawPosition {
    fn deserialize<D: de::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct PositionVisitor;

        impl<'de> Visitor<'de> for PositionVisitor {
            type Value = RawPosition;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("`first`, `last`, `{ before: <id> }` or `{ following: <id> }`")
            }

            fn visit_str<E: de::Error>(self, value: &str) -> Result<Self::Value, E> {
                match value {
                    "first" => Ok(RawPosition::First),
                    "last" => Ok(RawPosition::Last),
                    other => Err(E::invalid_value(de::Unexpected::Str(other), &self)),
                }
            }

            fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<Self::Value, A::Error> {
                let relative = RawRelativePosition::deserialize(MapAccessDeserializer::new(map))?;
                match (relative.before, relative.following) {
                    (Some(id), None) => Ok(RawPosition::Before(id)),
                    (None, Some(id)) => Ok(RawPosition::Following(id)),
                    _ => Err(de::Error::custom(
                        "a position needs exactly one of `before` and `following`",
                    )),
                }
            }
        }

        deserializer.deserialize_any(PositionVisitor)
    }
}

impl JsonSchema for RawPosition {
    fn schema_name() -> Cow<'static, str> {
        "Position".into()
    }

    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        let reference = json_schema!({ "type": "string", "pattern": REFERENCE_PATTERN });
        json_schema!({
            "description": "Place in the `contains` list of the receiving activity.",
            "oneOf": [
                { "enum": ["first", "last"] },
                {
                    "type": "object",
                    "properties": { "before": reference },
                    "required": ["before"],
                    "additionalProperties": false
                },
                {
                    "type": "object",
                    "properties": { "following": reference },
                    "required": ["following"],
                    "additionalProperties": false
                }
            ]
        })
    }
}

/// Fields replaced by an `override` operation. Lists are replaced as a whole.
// `#[serde(default)]` marks the fields whose schema is given with
// `schema_with` as optional: schemars cannot see their `Option` otherwise.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(rename = "OverrideFields")]
pub(crate) struct RawOverrideFields {
    pub(crate) name: Option<String>,
    pub(crate) status: Option<RawStatus>,
    pub(crate) description: Option<RawDescription>,
    pub(crate) tags: Option<Vec<String>>,
    #[serde(default)]
    #[schemars(schema_with = "references_schema")]
    pub(crate) inputs: Option<Vec<Ref>>,
    #[serde(default)]
    #[schemars(schema_with = "references_schema")]
    pub(crate) outputs: Option<Vec<Ref>>,
    pub(crate) entry_criteria: Option<Vec<String>>,
    pub(crate) exit_criteria: Option<Vec<String>>,
    #[serde(default)]
    #[schemars(schema_with = "references_schema")]
    pub(crate) after: Option<Vec<Ref>>,
    pub(crate) feedback: Option<Vec<RawBackwardLink>>,
    pub(crate) rework: Option<Vec<RawBackwardLink>>,
    pub(crate) responsibilities: Option<RawResponsibilities>,
    #[serde(default)]
    #[schemars(schema_with = "references_schema")]
    pub(crate) guidance: Option<Vec<Ref>>,
    pub(crate) level: Option<RawActivityLevel>,
    // Read only to report a dedicated diagnostic: the children of an
    // inherited activity change through `add`, `remove` and `replace`.
    #[serde(default)]
    #[schemars(skip)]
    pub(crate) contains: Option<Spanned<IgnoredAny>>,
}

/// One tailoring operation, read as a flat map; the combination of keys is
/// checked when converting to the model.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RawTailoringOperation {
    pub(crate) add: Option<Ref>,
    pub(crate) to: Option<Ref>,
    pub(crate) position: Option<Spanned<RawPosition>>,
    pub(crate) remove: Option<Ref>,
    pub(crate) replace: Option<Ref>,
    pub(crate) with: Option<Ref>,
    #[serde(rename = "override")]
    pub(crate) override_: Option<Ref>,
    pub(crate) set: Option<Spanned<RawOverrideFields>>,
}

impl JsonSchema for RawTailoringOperation {
    fn schema_name() -> Cow<'static, str> {
        "TailoringOperation".into()
    }

    fn json_schema(generator: &mut SchemaGenerator) -> Schema {
        let reference = json_schema!({ "type": "string", "pattern": REFERENCE_PATTERN });
        // Elements placed into the tree belong to this workspace.
        let id = json_schema!({ "type": "string", "pattern": ID_PATTERN });
        let position = generator.subschema_for::<RawPosition>();
        let set = generator.subschema_for::<RawOverrideFields>();
        json_schema!({
            "description": "An operation tailoring the base process.",
            "oneOf": [
                {
                    "type": "object",
                    "properties": { "add": id, "to": reference, "position": position },
                    "required": ["add", "to", "position"],
                    "additionalProperties": false
                },
                {
                    "type": "object",
                    "properties": { "remove": reference },
                    "required": ["remove"],
                    "additionalProperties": false
                },
                {
                    "type": "object",
                    "properties": { "replace": reference, "with": id },
                    "required": ["replace", "with"],
                    "additionalProperties": false
                },
                {
                    "type": "object",
                    "properties": { "override": reference, "set": set },
                    "required": ["override", "set"],
                    "additionalProperties": false
                }
            ]
        })
    }
}
