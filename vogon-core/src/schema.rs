//! JSON Schema of element files, generated from the raw types.

use schemars::generate::SchemaSettings;
use schemars::json_schema;

use crate::raw::{RawActivity, RawGuidance, RawProcess, RawRole, RawTask, RawWorkProduct};

/// JSON Schema (draft 2020-12) of an element file, for editors.
pub fn element_schema() -> serde_json::Value {
    let mut generator = SchemaSettings::draft2020_12()
        .for_deserialize()
        .into_generator();
    let kinds = [
        generator.subschema_for::<RawRole>(),
        generator.subschema_for::<RawWorkProduct>(),
        generator.subschema_for::<RawGuidance>(),
        generator.subschema_for::<RawTask>(),
        generator.subschema_for::<RawActivity>(),
        generator.subschema_for::<RawProcess>(),
    ];
    let definitions = generator.take_definitions(true);
    json_schema!({
        "$schema": "https://json-schema.org/draft/2020-12/schema",
        "title": "Vogon element",
        "description": "One element of a Vogon workspace. Each file holds exactly one element.",
        "oneOf": kinds,
        "$defs": definitions
    })
    .to_value()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn schema_has_one_alternative_per_kind() {
        let schema = element_schema();
        assert_eq!(schema["oneOf"].as_array().unwrap().len(), 6);
    }
}
