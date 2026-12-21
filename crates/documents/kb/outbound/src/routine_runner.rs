//! Starts the routines named by Smart Rule `run_routine` actions through the routines
//! service, which keeps ownership and allowance checks.

use std::sync::Arc;

use kb_core::{models::KbError, ports::KbRoutineRunner};
use routines_core::RoutineService;
use rox_user_id::user_id::RoxUserIdStr;
use uuid::Uuid;

/// [`KbRoutineRunner`] backed by a [`RoutineService`] client.
#[derive(Clone)]
pub struct RoutineServiceKbRunner {
    service: Arc<dyn RoutineService>,
}

impl RoutineServiceKbRunner {
    /// Start routines through `service`.
    pub fn new(service: Arc<dyn RoutineService>) -> Self {
        Self { service }
    }
}

impl KbRoutineRunner for RoutineServiceKbRunner {
    #[tracing::instrument(
        name = "kb.smart_rule.start_routine",
        skip_all,
        err,
        fields(routine_id = %routine_id)
    )]
    async fn run_routine(&self, owner: &str, routine_id: Uuid) -> Result<(), KbError> {
        let owner = RoxUserIdStr::try_from(owner.to_owned()).map_err(|_| {
            KbError::Internal(anyhow::anyhow!("smart rule creator is not a valid user id"))
        })?;
        self.service
            .run_now(&owner, routine_id)
            .await
            .map_err(KbError::Internal)?;
        Ok(())
    }
}
