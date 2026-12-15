use std::sync::Arc;

use tokio::sync::mpsc::Sender;
use tokio::sync::oneshot;

use crate::agent::{Answer, PermissionRequest};
use crate::permission::Policy;
use crate::tool::{Preview, ToolError};

/// How the tools get permission to run: from the policy or, when it says so, from the user.
#[derive(Clone)]
pub struct Permissions {
    pub policy: Arc<dyn Policy>,
    /// Goes to the front end. When nobody receives a request, the call counts as refused.
    pub requests: Sender<PermissionRequest>,
}

impl Permissions {
    /// Waits for the user's answer, for as long as it takes. `Err` unless the user approved.
    pub(super) async fn ask(&self, description: String, preview: Preview) -> Result<(), ToolError> {
        let (reply, answer) = oneshot::channel();
        let request = PermissionRequest {
            description,
            preview,
            reply,
        };
        // A request nobody receives is dropped with its `reply`, so it ends as refused below.
        drop(self.requests.send(request).await);

        match answer.await {
            Ok(Answer::Approved) => Ok(()),
            Ok(Answer::Refused) | Err(_) => Err(ToolError::Refused),
        }
    }
}
