//! The APIs of the model services, each spoken by one client, and where their requests go.

mod endpoint;
mod interface;
mod responses;

pub(crate) use endpoint::{Auth, join};
pub use endpoint::{Endpoint, EndpointError};
pub use interface::{Api, ModelEvents};
pub use responses::ResponsesApi;
