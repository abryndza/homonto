//! The provider for Azure through the Responses API.

mod api;
mod config;
mod conversation;
mod error;
mod events;
mod provider;
mod request;

pub use config::{AzureConfig, EndpointError};
pub use provider::AzureProvider;
