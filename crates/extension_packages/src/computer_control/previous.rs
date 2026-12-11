//! Previous release `0.1.0` server entry for rollback testing (`0.1.1 -> 0.1.0`).

use crate::computer_control::adapter::DesktopCuaExecutor;
use crate::computer_control::{ComputerControlService, ComputerControlSettings};
use std::sync::Arc;

pub const VERSION_PREVIOUS: &str = "0.1.0";

/// Creates a `0.1.0`-compatible `ComputerControlService` instance (fixed default max edge 1568).
pub fn create_v0_1_0(executor: Arc<dyn DesktopCuaExecutor>) -> ComputerControlService {
    ComputerControlService::new(executor, ComputerControlSettings::default())
}
