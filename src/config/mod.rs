//! The settings of one run of the program. `Config::load` is the only place that reads the
//! environment.

pub mod utils;

use std::{io, sync::Arc};

use crate::{
    provider::{
        Provider,
        openai_responses::{self, OpenAiResponsesConfig, OpenAiResponsesProvider},
    },
    tool::{self, BuildTool},
};
use utils::{PositiveNumberError, context, read, read_positive_number};

pub(crate) const ENDPOINT_VARIABLE: &str = "AZURE_OPENAI_ENDPOINT";
const KEY_VARIABLE: &str = "AZURE_OPENAI_KEY";
const MAX_TOOL_CONCURRENCY_VARIABLE: &str = "HARNESS_MAX_TOOL_CONCURRENCY";
const DEFAULT_MAX_TOOL_CONCURRENCY: usize = 10;
pub(crate) const MAX_TURN_REQUESTS_VARIABLE: &str = "HARNESS_MAX_TURN_REQUESTS";
const DEFAULT_MAX_TURN_REQUESTS: usize = 25;

const SYSTEM_PROMPT: &str = include_str!("../../prompts/system.md");

pub struct Config {
    provider: Arc<dyn Provider>,
    system_prompt: String,
    max_tool_concurrency: usize,
    max_turn_requests: usize,
    build_tool: BuildTool,
}

impl Config {
    /// The config from the environment, with the built-in tools. A missing or wrong value
    /// is an error.
    pub fn load() -> Result<Self, ConfigError> {
        let provider_config =
            OpenAiResponsesConfig::new(read(ENDPOINT_VARIABLE)?, read(KEY_VARIABLE)?)?;
        let cwd = std::env::current_dir().map_err(ConfigError::WorkingDirectory)?;

        Ok(Self::new(
            Arc::new(OpenAiResponsesProvider::new(provider_config)),
            system_prompt(&cwd),
            read_positive_number(MAX_TOOL_CONCURRENCY_VARIABLE, DEFAULT_MAX_TOOL_CONCURRENCY)?,
            read_positive_number(MAX_TURN_REQUESTS_VARIABLE, DEFAULT_MAX_TURN_REQUESTS)?,
            Arc::new(tool::build),
        ))
    }

    pub fn new(
        provider: Arc<dyn Provider>,
        system_prompt: String,
        max_tool_concurrency: usize,
        max_turn_requests: usize,
        build_tool: BuildTool,
    ) -> Self {
        Self {
            provider,
            system_prompt,
            max_tool_concurrency,
            max_turn_requests,
            build_tool,
        }
    }

    /// The provider to send the next request to.
    pub fn provider(&self) -> Arc<dyn Provider> {
        self.provider.clone()
    }

    pub fn system_prompt(&self) -> &str {
        &self.system_prompt
    }

    /// The most tool calls that run at the same time.
    pub(crate) fn max_tool_concurrency(&self) -> usize {
        self.max_tool_concurrency
    }

    /// The most requests to the model in one turn.
    pub(crate) fn max_turn_requests(&self) -> usize {
        self.max_turn_requests
    }

    pub(crate) fn build_tool(&self) -> &BuildTool {
        &self.build_tool
    }
}

/// The prompt file followed by the description of the machine the program runs on.
fn system_prompt(cwd: &std::path::Path) -> String {
    // The file ends with a newline, which the separator below already gives.
    format!(
        "{}\n\n{}",
        SYSTEM_PROMPT.trim_end(),
        context(cwd, std::env::consts::OS)
    )
}

/// A value the program needs to start is missing or wrong.
#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error(transparent)]
    Env(#[from] utils::Error),

    #[error(transparent)]
    Limit(#[from] PositiveNumberError),

    #[error(transparent)]
    Provider(#[from] openai_responses::ConfigError),

    #[error("cannot read the working directory: {0}")]
    WorkingDirectory(#[source] io::Error),
}
