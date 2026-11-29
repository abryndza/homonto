//! The provider for Azure through the Responses API.

mod config;
mod provider;

pub use config::{AzureConfig, AzureConfigError, EndpointError};
pub use provider::AzureProvider;
