//! The provider for Azure through the Responses API.

mod api;
mod config;
mod conversation;
mod events;
mod provider;
mod request;

pub(crate) use config::AzureConfig;
pub(crate) use provider::AzureProvider;
