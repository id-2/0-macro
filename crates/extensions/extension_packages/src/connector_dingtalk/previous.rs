//! Previous release `0.1.0` server entry for `rox.connector.dingtalk` rollback verification.

use crate::connector_dingtalk::{DingtalkConnectorService, DingtalkSettings};
use crate::provider_cli::CliExecutor;
use std::sync::Arc;

pub const VERSION_PREVIOUS: &str = "0.1.0";

pub fn create_v0_1_0(executor: Arc<dyn CliExecutor>) -> DingtalkConnectorService {
    DingtalkConnectorService::new(executor, DingtalkSettings::default())
}
