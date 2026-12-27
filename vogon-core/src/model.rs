//! The loaded workspace, independent from YAML.
//!
//! Every reference is resolved: a local reference points to an element of
//! the workspace, a reference `alias:id` to an element of the dependency
//! with this alias, in both cases with an expected kind.

use std::collections::BTreeMap;
use std::fmt;
use std::path::PathBuf;
use std::sync::Arc;

use crate::diagnostic::Lints;
use crate::resolved;
use crate::source::Span;

/// Identifier of an element or alias of a dependency: lowercase ASCII
/// letters, digits and `-`, not empty.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Id(String);

impl Id {
    /// Validates an identifier.
    pub fn new(text: &str) -> Option<Self> {
        let valid = !text.is_empty()
            && text
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-');
        valid.then(|| Self(text.to_owned()))
    }

    /// The identifier as written.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for Id {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// What a reference designates.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum Target {
    /// An element of the current workspace.
    Local(Id),
    /// An element of a dependency, written `alias:id`.
    External {
        /// Alias of the dependency in the manifest.
        alias: Id,
        /// Element of the dependency.
        id: Id,
    },
}

impl fmt::Display for Target {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Target::Local(id) => write!(f, "{id}"),
            Target::External { alias, id } => write!(f, "{alias}:{id}"),
        }
    }
}

/// A reference to an element, with its location.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reference {
    /// Designated element.
    pub target: Target,
    /// Location of the reference.
    pub span: Span,
}

/// Kind of an element.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Kind {
    /// [`Role`].
    Role,
    /// [`WorkProduct`].
    WorkProduct,
    /// [`Guidance`].
    Guidance,
    /// [`Task`].
    Task,
    /// [`Activity`].
    Activity,
    /// [`Process`].
    Process,
}

impl Kind {
    /// Every kind.
    pub const ALL: &[Kind] = &[
        Kind::Role,
        Kind::WorkProduct,
        Kind::Guidance,
        Kind::Task,
        Kind::Activity,
        Kind::Process,
    ];

    /// The kind as written in element files.
    pub fn as_str(self) -> &'static str {
        match self {
            Kind::Role => "role",
            Kind::WorkProduct => "work_product",
            Kind::Guidance => "guidance",
            Kind::Task => "task",
            Kind::Activity => "activity",
            Kind::Process => "process",
        }
    }
}

impl fmt::Display for Kind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// Lifecycle status of an element.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Status {
    /// Being written.
    Draft,
    /// Under review.
    Review,
    /// Approved.
    Approved,
    /// Kept for reference, should not be used anymore.
    Deprecated,
}

/// Description of an element.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Description {
    /// Text written in the element file.
    Inline(String),
    /// Markdown file, relative to the element file.
    File {
        /// Path of the file.
        path: PathBuf,
        /// Content of the file.
        content: String,
    },
}

/// Fields shared by every element.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Common {
    /// Unique identifier in the workspace.
    pub id: Id,
    /// Location of the identifier.
    pub span: Span,
    /// Human-readable name.
    pub name: String,
    /// Lifecycle status.
    pub status: Status,
    /// Description.
    pub description: Description,
    /// Free tags.
    pub tags: Vec<String>,
}

/// A set of responsibilities held by a person or a team.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Role {
    /// Shared fields.
    pub common: Common,
}

/// Something a task consumes or produces.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct WorkProduct {
    /// Shared fields.
    pub common: Common,
    /// Role owning the work product.
    pub owner: Reference,
    /// Supporting guidance.
    pub guidance: Vec<Reference>,
}

/// Type of a guidance.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GuidanceType {
    /// Template.
    Template,
    /// Checklist.
    Checklist,
    /// Example.
    Example,
    /// Guideline.
    Guideline,
}

/// Supporting material.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Guidance {
    /// Shared fields.
    pub common: Common,
    /// Type of material.
    pub guidance_type: GuidanceType,
}

/// A feedback or rework link to an upstream task.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct BackwardLink {
    /// Upstream task.
    pub to: Reference,
    /// When the link is taken.
    pub condition: String,
}

/// Roles involved in a task.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Responsibilities {
    /// Roles doing the work.
    pub responsible: Vec<Reference>,
    /// The single role answerable for the work.
    pub accountable: Reference,
    /// Roles helping the responsible roles (RASIC only).
    pub support: Vec<Reference>,
    /// Roles whose opinion is sought.
    pub consulted: Vec<Reference>,
    /// Roles kept informed.
    pub informed: Vec<Reference>,
}

/// A unit of work.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Task {
    /// Shared fields.
    pub common: Common,
    /// Work products consumed.
    pub inputs: Vec<Reference>,
    /// Work products produced.
    pub outputs: Vec<Reference>,
    /// Conditions to start the task.
    pub entry_criteria: Vec<String>,
    /// Conditions to finish the task.
    pub exit_criteria: Vec<String>,
    /// Sibling elements that must be done first.
    pub after: Vec<Reference>,
    /// Information flowing back to upstream tasks.
    pub feedback: Vec<BackwardLink>,
    /// Upstream tasks to perform again.
    pub rework: Vec<BackwardLink>,
    /// Roles involved.
    pub responsibilities: Responsibilities,
    /// Supporting guidance.
    pub guidance: Vec<Reference>,
}

/// Informative level of an activity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ActivityLevel {
    /// A phase.
    Phase,
    /// Any other grouping.
    Activity,
}

/// A group of tasks and activities.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Activity {
    /// Shared fields.
    pub common: Common,
    /// Informative level.
    pub level: ActivityLevel,
    /// Children, in display order. Always local references.
    pub contains: Vec<Reference>,
    /// Sibling elements that must be done first.
    pub after: Vec<Reference>,
}

/// How a process gets its tree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Structure {
    /// The process lists its children, always local references.
    Contains(Vec<Reference>),
    /// The process tailors another process.
    Extends {
        /// Base process.
        base: Reference,
        /// Operations applied to the base process, in order.
        tailoring: Vec<TailoringOperation>,
    },
}

/// The top-level element.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Process {
    /// Shared fields.
    pub common: Common,
    /// Role owning the process.
    pub owner: Reference,
    /// Tree of the process.
    pub structure: Structure,
}

/// Where an `add` operation inserts an element.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Position {
    /// At the beginning of the list.
    First,
    /// At the end of the list.
    Last,
    /// Just before an element of the list.
    Before(Reference),
    /// Just after an element of the list.
    Following(Reference),
}

/// Fields replaced by an `override` operation. Absent fields are inherited.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct OverrideFields {
    /// `name`.
    pub name: Option<String>,
    /// `status`.
    pub status: Option<Status>,
    /// `description`.
    pub description: Option<Description>,
    /// `tags`.
    pub tags: Option<Vec<String>>,
    /// `inputs`.
    pub inputs: Option<Vec<Reference>>,
    /// `outputs`.
    pub outputs: Option<Vec<Reference>>,
    /// `entry_criteria`.
    pub entry_criteria: Option<Vec<String>>,
    /// `exit_criteria`.
    pub exit_criteria: Option<Vec<String>>,
    /// `after`.
    pub after: Option<Vec<Reference>>,
    /// `feedback`.
    pub feedback: Option<Vec<BackwardLink>>,
    /// `rework`.
    pub rework: Option<Vec<BackwardLink>>,
    /// `responsibilities`.
    pub responsibilities: Option<Responsibilities>,
    /// `guidance`.
    pub guidance: Option<Vec<Reference>>,
    /// `level`.
    pub level: Option<ActivityLevel>,
}

/// An operation tailoring a base process.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TailoringOperation {
    /// Inserts an element of the current workspace into an inherited activity.
    Add {
        /// Task or activity of the current workspace: a local reference.
        element: Reference,
        /// Inherited activity receiving the element.
        to: Reference,
        /// Place in the `contains` list.
        position: Position,
    },
    /// Removes an inherited task or activity with its subtree.
    Remove {
        /// Removed element.
        target: Reference,
    },
    /// Substitutes an inherited element, at the same place.
    Replace {
        /// Replaced element.
        target: Reference,
        /// Task or activity of the current workspace: a local reference.
        with: Reference,
    },
    /// Replaces fields of an inherited element.
    Override {
        /// Modified element.
        target: Reference,
        /// New values.
        set: Box<OverrideFields>,
    },
}

/// One element of a workspace.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Element {
    /// A role.
    Role(Role),
    /// A work product.
    WorkProduct(WorkProduct),
    /// A guidance.
    Guidance(Guidance),
    /// A task.
    Task(Task),
    /// An activity.
    Activity(Activity),
    /// A process.
    Process(Process),
}

impl Element {
    /// Kind of the element.
    pub fn kind(&self) -> Kind {
        match self {
            Element::Role(_) => Kind::Role,
            Element::WorkProduct(_) => Kind::WorkProduct,
            Element::Guidance(_) => Kind::Guidance,
            Element::Task(_) => Kind::Task,
            Element::Activity(_) => Kind::Activity,
            Element::Process(_) => Kind::Process,
        }
    }

    /// Fields shared by every element.
    pub fn common(&self) -> &Common {
        match self {
            Element::Role(e) => &e.common,
            Element::WorkProduct(e) => &e.common,
            Element::Guidance(e) => &e.common,
            Element::Task(e) => &e.common,
            Element::Activity(e) => &e.common,
            Element::Process(e) => &e.common,
        }
    }

    /// Identifier of the element.
    pub fn id(&self) -> &Id {
        &self.common().id
    }
}

/// Responsibility model selected in the manifest.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ResponsibilityModel {
    /// Responsible, Accountable, Support, Informed, Consulted.
    Rasic,
    /// Responsible, Accountable, Consulted, Informed.
    Raci,
}

/// Output format of the generated documentation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub enum Format {
    /// GitHub-Flavored Markdown, the default. Other formats are meant to be
    /// derived from it.
    #[default]
    Markdown,
}

impl Format {
    /// Name of the format, as written in the manifest and on the command
    /// line.
    pub fn name(self) -> &'static str {
        match self {
            Format::Markdown => "markdown",
        }
    }
}

impl std::fmt::Display for Format {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.name())
    }
}

/// A workspace this one depends on.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Dependency {
    /// Alias used as a reference prefix.
    pub alias: Id,
    /// Directory of the dependency, relative to the manifest.
    pub path: PathBuf,
    /// Location of the path in the manifest.
    pub span: Span,
}

/// Content of `vogon.yaml`.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Manifest {
    /// Workspace name.
    pub name: String,
    /// Responsibility model.
    pub responsibility_model: ResponsibilityModel,
    /// Glob patterns of the element files, relative to the manifest.
    pub sources: Vec<String>,
    /// Dependencies, by alias.
    pub dependencies: Vec<Dependency>,
    /// Lint configuration.
    pub lints: Lints,
    /// Output format of `vogon build` (`build.format`), when the manifest
    /// sets one.
    pub format: Option<Format>,
}

/// A loaded workspace.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Workspace {
    /// Directory of the manifest.
    pub root: PathBuf,
    /// The manifest.
    pub manifest: Manifest,
    /// Every element, by id.
    pub elements: BTreeMap<Id, Element>,
    /// Workspaces of the dependencies, by alias. A workspace reached through
    /// several paths is loaded once and shared.
    pub dependencies: BTreeMap<Id, Arc<Workspace>>,
    /// The tree of every process of the workspace, tailoring applied, by id.
    pub processes: BTreeMap<Id, resolved::Process>,
}

impl Workspace {
    /// Element designated by `target`: an element of this workspace, or of
    /// the dependency with the alias.
    pub fn get(&self, target: &Target) -> Option<&Element> {
        match target {
            Target::Local(id) => self.elements.get(id),
            Target::External { alias, id } => self.dependencies.get(alias)?.elements.get(id),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn id_accepts_lowercase_digits_and_hyphens() {
        assert_eq!(Id::new("design-2").unwrap().as_str(), "design-2");
        assert!(Id::new("-").is_some());
    }

    #[test]
    fn id_rejects_anything_else() {
        for text in ["", "Design", "design_doc", "corp:x", "é", "a b"] {
            assert_eq!(Id::new(text), None, "{text:?}");
        }
    }
}
