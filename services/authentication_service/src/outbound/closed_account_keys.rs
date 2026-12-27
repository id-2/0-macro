//! Revokes closed accounts' personal inference keys in OmniRoute Core.

use rootcause::{Report, prelude::ResultExt};
use uuid::Uuid;

use crate::service::{
    inference_keys::{InferenceKeyService, OmniRouteCoreClient},
    user::closure_work::{InferenceKeyRevoker, KeysRevoked},
};

/// Core's per-key response is the confirmation. Without Core configured there
/// are no keys.
#[derive(Clone, Copy, Debug, Default)]
pub struct CoreKeyRevoker;

impl InferenceKeyRevoker for CoreKeyRevoker {
    #[tracing::instrument(skip_all, fields(account_id = %account), err)]
    async fn revoke_all(&self, account: Uuid) -> Result<KeysRevoked, Report> {
        let Some(client) =
            OmniRouteCoreClient::from_env().context("failed to build the OmniRoute Core client")?
        else {
            return Ok(KeysRevoked::NotIssued);
        };
        InferenceKeyService::new(client)
            .revoke_all_for_account(account)
            .await
            .context("failed to revoke inference keys")?;
        Ok(KeysRevoked::All)
    }
}
