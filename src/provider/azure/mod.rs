//! The provider for Azure through the Responses API.

mod config;
mod provider;

pub(crate) use config::{AzureConfig, AzureConfigError, EndpointError};
pub(crate) use provider::AzureProvider;
