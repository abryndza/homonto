use crate::api::EndpointError;
use crate::config::ValueError;

/// Why a provider could not build its endpoint from the configuration.
#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub(crate) enum LoadError {
    #[error(transparent)]
    Value(#[from] ValueError),

    #[error("{key}: {source}")]
    Endpoint {
        /// The config key the URL was read from.
        key: &'static str,
        #[source]
        source: EndpointError,
    },
}
