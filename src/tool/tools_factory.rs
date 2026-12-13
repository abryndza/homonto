//! The only place that knows every tool: what to tell the model about them and how to turn its
//! tool calls into executions.

use serde::de::DeserializeOwned;

use crate::provider::ToolSpec;
use crate::tool::read::Read;
use crate::tool::{ToolError, ToolExecution};

pub fn specs() -> Vec<ToolSpec> {
    vec![Read::spec()]
}

/// `arguments` is the JSON string the model wrote.
pub fn create(name: &str, arguments: &str) -> Result<Box<dyn ToolExecution>, ToolError> {
    match name {
        Read::NAME => parse::<Read>(arguments),
        _ => Err(ToolError::UnknownTool(name.to_owned())),
    }
}

fn parse<T>(arguments: &str) -> Result<Box<dyn ToolExecution>, ToolError>
where
    T: ToolExecution + DeserializeOwned + 'static,
{
    match serde_json::from_str::<T>(arguments) {
        Ok(execution) => Ok(Box::new(execution)),
        Err(error) => Err(ToolError::InvalidArguments(error.to_string())),
    }
}

#[cfg(test)]
mod tests {
    use serde_json::{Map, Value, json};

    use super::*;

    #[test]
    fn a_read_call_becomes_an_execution_with_its_arguments() {
        let execution = create("read", r#"{"path":"src/main.rs"}"#).unwrap();

        assert_eq!(execution.describe(), "read src/main.rs");
    }

    #[test]
    fn an_unknown_tool_is_an_error_that_names_it() {
        assert_eq!(
            create("fly", "{}").err(),
            Some(ToolError::UnknownTool("fly".to_owned()))
        );
    }

    #[test]
    fn a_missing_argument_is_an_error() {
        assert_invalid_arguments("read", "{}");
    }

    #[test]
    fn arguments_that_are_not_json_are_an_error() {
        assert_invalid_arguments("read", "src/main.rs");
    }

    /// The schema is written by hand next to the struct with the arguments, so they can drift
    /// apart.
    #[test]
    fn every_spec_matches_the_arguments_its_tool_takes() {
        let specs = specs();
        assert_ne!(specs.len(), 0);

        for spec in specs {
            let mut arguments = example_arguments(&spec);
            assert!(
                create(spec.name, &json!(arguments).to_string()).is_ok(),
                "{} rejects {arguments:?}",
                spec.name
            );

            arguments.insert("unexpected".to_owned(), json!(1));
            assert_invalid_arguments(spec.name, &json!(arguments).to_string());
        }
    }

    #[test]
    fn every_schema_is_strict() {
        let specs = specs();
        assert_ne!(specs.len(), 0);

        for ToolSpec { parameters, .. } in specs {
            let properties: Vec<&String> = properties(&parameters).keys().collect();
            assert_eq!(parameters.get("required"), Some(&json!(properties)));
            assert_eq!(parameters.get("additionalProperties"), Some(&json!(false)));
        }
    }

    fn assert_invalid_arguments(name: &str, arguments: &str) {
        let error = create(name, arguments).err();

        assert!(
            matches!(error, Some(ToolError::InvalidArguments(_))),
            "{name} {arguments}: {error:?}"
        );
    }

    fn example_arguments(spec: &ToolSpec) -> Map<String, Value> {
        properties(&spec.parameters)
            .iter()
            .map(|(name, property)| (name.clone(), example(property)))
            .collect()
    }

    fn example(property: &Value) -> Value {
        match property.get("type").and_then(Value::as_str) {
            Some("string") => json!("text"),
            other => panic!("no example for an argument of type {other:?}"),
        }
    }

    fn properties(parameters: &Value) -> &Map<String, Value> {
        parameters
            .get("properties")
            .and_then(Value::as_object)
            .expect("the schema has no properties")
    }
}
