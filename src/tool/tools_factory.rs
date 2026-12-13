//! The only place that knows every tool: what to tell the model about them and how to turn its
//! tool calls into executions.

use schemars::JsonSchema;
use schemars::generate::SchemaSettings;
use schemars::transform::RestrictFormats;
use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::provider::ToolSpec;
use crate::tool::read::Read;
use crate::tool::{ToolError, ToolExecution};

pub fn specs() -> Vec<ToolSpec> {
    vec![spec::<Read>(Read::NAME, Read::DESCRIPTION)]
}

pub fn create(name: &str, arguments: Value) -> Result<Box<dyn ToolExecution>, ToolError> {
    match name {
        Read::NAME => Ok(Box::new(parse::<Read>(arguments)?)),
        _ => Err(ToolError::UnknownTool(name.to_owned())),
    }
}

/// The schema comes from the same struct that `parse` reads the arguments into, so the two can't
/// drift apart.
fn spec<T: JsonSchema>(name: &'static str, description: &'static str) -> ToolSpec {
    // 2020-12 is a released version of JSON Schema, all of them are called drafts. It is named here
    // because `default()` may move to another version when schemars is updated.
    let mut schema = SchemaSettings::draft2020_12()
        // Strict mode of the API wants every argument in `required`, and null for one that is not
        // set. schemars lists an `Option` there only for a type that is serialized.
        .for_serialize()
        // Drops the names of Rust types, e.g. `uint`, which JSON Schema doesn't have.
        .with_transform(RestrictFormats::default())
        .into_generator()
        .into_root_schema_for::<T>();
    schema.remove("$schema");
    // The name and the doc comment of the Rust type are for us. The model gets `description`.
    schema.remove("title");
    schema.remove("description");

    ToolSpec {
        name,
        description,
        parameters: schema.into(),
    }
}

fn parse<T: DeserializeOwned>(arguments: Value) -> Result<T, ToolError> {
    serde_json::from_value(arguments)
        .map_err(|error| ToolError::InvalidArguments(error.to_string()))
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn the_schema_of_read_describes_its_arguments() {
        let parameters = specs()
            .into_iter()
            .find(|spec| spec.name == "read")
            .map(|spec| spec.parameters);

        assert_eq!(
            parameters,
            Some(json!({
                "type": "object",
                "properties": {
                    "path": {
                        "type": "string",
                        "description": "Absolute, or relative to the working directory.",
                    },
                    "offset": {
                        "type": ["integer", "null"],
                        "minimum": 0,
                        "description": "The number of the first line to read, counted from 1. \
                            Null reads from the start.",
                    },
                    "limit": {
                        "type": ["integer", "null"],
                        "minimum": 0,
                        "description": "How many lines to read, at most 2000. Null reads as many \
                            as fit.",
                    },
                },
                "required": ["path", "offset", "limit"],
                "additionalProperties": false,
            }))
        );
    }

    #[test]
    fn every_tool_the_model_knows_can_be_created() {
        for spec in specs() {
            let error = create(spec.name, json!({})).err();

            assert!(
                !matches!(error, Some(ToolError::UnknownTool(_))),
                "{error:?}"
            );
        }
    }

    #[test]
    fn a_read_call_becomes_an_execution_with_its_arguments() {
        let execution = create("read", json!({"path": "src/main.rs"})).unwrap();

        assert_eq!(execution.describe(), "read src/main.rs");
    }

    #[test]
    fn null_arguments_are_like_missing_ones() {
        let arguments = json!({"path": "src/main.rs", "offset": null, "limit": null});

        assert!(create("read", arguments).is_ok());
    }

    #[test]
    fn an_unknown_tool_is_an_error_that_names_it() {
        assert_eq!(
            create("fly", json!({})).err(),
            Some(ToolError::UnknownTool("fly".to_owned()))
        );
    }

    #[test]
    fn a_missing_argument_is_an_error() {
        assert_invalid_arguments(json!({}));
    }

    #[test]
    fn an_unexpected_argument_is_an_error() {
        assert_invalid_arguments(json!({"path": "src/main.rs", "depth": 10}));
    }

    #[test]
    fn arguments_that_are_not_json_are_an_error() {
        assert_invalid_arguments(json!("src/main.rs"));
    }

    fn assert_invalid_arguments(arguments: Value) {
        let error = create("read", arguments).err();

        assert!(
            matches!(error, Some(ToolError::InvalidArguments(_))),
            "{error:?}"
        );
    }
}
