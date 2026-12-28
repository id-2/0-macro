//! Visual identities of the top-level steps of a routine. The executor never
//! reads these records. A new program revision gets a new, independent layout.
use rox_uuid::{Uuid, generate_uuid_v7};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashSet;
use utoipa::ToSchema;

#[cfg(test)]
mod test;

/// A step's representation in history, without its title, code or instructions.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, ToSchema, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum FlowStepKind {
    /// A code step.
    Code,
    /// A handoff to the routine's agent.
    Agent,
}

/// One position in world coordinates. A missing position means automatic placement.
#[derive(Clone, Debug, Deserialize, Serialize, ToSchema, PartialEq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FlowPosition {
    /// Stable identity within this routine.
    pub node_id: Uuid,
    /// Horizontal offset in pixels.
    pub x: f64,
    /// Vertical offset in pixels.
    pub y: f64,
}

/// The IDs and kinds are parallel arrays indexed by top-level StepPath.
#[derive(Clone, Debug, Serialize, ToSchema, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct FlowBinding {
    /// Routine owning this map.
    pub schedule_id: Uuid,
    /// Program revision. Old maps are never rebound to a new revision.
    pub revision: i64,
    /// Server-issued node identities in program order.
    pub node_ids: Vec<Uuid>,
    /// Kinds of the steps at that exact revision.
    pub step_kinds: Vec<FlowStepKind>,
    /// Independent compare-and-swap token for visual edits.
    pub layout_revision: i64,
    /// Manually positioned nodes only.
    pub positions: Vec<FlowPosition>,
}

/// Replace the current revision's positions without touching executable state.
#[derive(Clone, Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FlowLayoutUpdate {
    /// The program displayed to the person.
    pub expected_revision: i64,
    /// The last layout they saw.
    pub expected_layout_revision: i64,
    /// Complete replacement. An empty list resets the layout.
    pub positions: Vec<FlowPosition>,
}

/// A permutation only. The client has no field through which to replace code or policy.
#[derive(Clone, Debug, Deserialize, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct FlowOrder {
    /// Base version.
    pub expected_revision: i64,
    /// Last seen layout version.
    pub expected_layout_revision: i64,
    /// Each of the server's current IDs, once.
    pub node_ids: Vec<Uuid>,
}

/// A stale writer can offer to reload without receiving any program data.
#[derive(Clone, Debug, Serialize, ToSchema, thiserror::Error)]
#[error("the routine or its layout changed")]
#[serde(rename_all = "camelCase")]
pub struct FlowConflict {
    /// Submitted program revision.
    pub expected_revision: i64,
    /// Current program revision.
    pub actual_revision: i64,
    /// Submitted layout revision.
    pub expected_layout_revision: i64,
    /// Current layout revision.
    pub actual_layout_revision: i64,
}

/// The change would not represent the current routine.
#[derive(Debug, thiserror::Error)]
#[error("invalid routine flow, node list or coordinates")]
pub struct InvalidFlow;

const MAX_COORDINATE: f64 = 1_000_000.0;

fn step_kinds(task: &Value) -> Option<Vec<FlowStepKind>> {
    if task.get("steps").is_none() {
        routine_program::RoutineProgram::from_task(task).ok()?;
        return Some(vec![FlowStepKind::Agent]);
    }
    let steps = task.get("steps")?.as_array()?;
    if !(1..=routine_program::limits::MAX_STEPS).contains(&steps.len()) {
        return None;
    }
    steps
        .iter()
        .map(|step| match step.get("type")?.as_str()? {
            "code" => Some(FlowStepKind::Code),
            "agent" => Some(FlowStepKind::Agent),
            _ => None,
        })
        .collect()
}

impl FlowBinding {
    /// A legacy single-agent task has one synthetic, non-reorderable step.
    pub fn initial(schedule_id: Uuid, revision: i64, task: &Value) -> Option<Self> {
        let step_kinds = step_kinds(task)?;
        Some(Self {
            schedule_id,
            revision,
            node_ids: step_kinds.iter().map(|_| generate_uuid_v7()).collect(),
            step_kinds,
            layout_revision: 0,
            positions: vec![],
        })
    }

    /// Check both counters against one locked snapshot.
    pub fn check_version(&self, revision: i64, layout: i64) -> Result<(), FlowConflict> {
        if revision != self.revision || layout != self.layout_revision {
            return Err(FlowConflict {
                expected_revision: revision,
                actual_revision: self.revision,
                expected_layout_revision: layout,
                actual_layout_revision: self.layout_revision,
            });
        }
        Ok(())
    }

    /// Reject duplicates, another routine's IDs and unbounded coordinates.
    pub fn apply_layout(&mut self, update: FlowLayoutUpdate) -> anyhow::Result<()> {
        self.check_version(update.expected_revision, update.expected_layout_revision)?;
        let mut seen = HashSet::new();
        if update.positions.len() > self.node_ids.len()
            || update.positions.iter().any(|p| {
                !seen.insert(p.node_id)
                    || !self.node_ids.contains(&p.node_id)
                    || !p.x.is_finite()
                    || !p.y.is_finite()
                    || p.x.abs() > MAX_COORDINATE
                    || p.y.abs() > MAX_COORDINATE
            })
        {
            return Err(InvalidFlow.into());
        }
        self.layout_revision = self.layout_revision.checked_add(1).ok_or(InvalidFlow)?;
        self.positions = update.positions;
        Ok(())
    }

    /// Only reorder existing steps in the stored task. Keep all other fields
    /// for the normal target, identity, and code checks in replace_one.
    pub fn reordered_task(&self, order: &FlowOrder, task: &Value) -> anyhow::Result<Value> {
        self.check_version(order.expected_revision, order.expected_layout_revision)?;
        let steps = task
            .get("steps")
            .and_then(Value::as_array)
            .ok_or(InvalidFlow)?;
        if steps.len() != self.node_ids.len()
            || order.node_ids.len() != steps.len()
            || order.node_ids.iter().collect::<HashSet<_>>().len() != steps.len()
        {
            return Err(InvalidFlow.into());
        }
        // Legacy output names are assigned in the original order. Otherwise
        // two steps titled "Find" could silently exchange find and find_2.
        // Name the top-level steps in isolation: their namespace is independent
        // of each sub-routine. Copy only missing IDs back into the raw steps.
        let needs_id = |step: &Value| step["type"] == "code" && step["id"].is_null();
        let named = steps
            .iter()
            .any(needs_id)
            .then(|| crate::code_check::named_steps(&serde_json::json!({"steps": steps})));
        let mut sorted = Vec::with_capacity(steps.len());
        for id in &order.node_ids {
            let index = self
                .node_ids
                .iter()
                .position(|n| n == id)
                .ok_or(InvalidFlow)?;
            let mut step = steps[index].clone();
            if let Some(named) = &named
                && needs_id(&step)
            {
                let output = named["steps"][index]["id"].as_str().ok_or(InvalidFlow)?;
                step["id"] = Value::String(output.to_owned());
            }
            sorted.push(step);
        }
        let mut next = task.clone();
        next["steps"] = Value::Array(sorted);
        Ok(next)
    }

    /// Carry a layout across a revision. A list editor without an ID map
    /// preserves an untouched sequence, or uniquely identifiable exact matches.
    /// Never infer identity from an output name, title or index after an edit.
    pub fn successor(
        &self,
        task: &Value,
        next: &Value,
        order: Option<&FlowOrder>,
    ) -> anyhow::Result<Self> {
        let revision = self.revision.checked_add(1).ok_or(InvalidFlow)?;
        if task.get("steps").is_none() || next.get("steps").is_none() {
            if order.is_some() {
                return Err(InvalidFlow.into());
            }
            if task == next {
                return Ok(Self {
                    revision,
                    layout_revision: 0,
                    ..self.clone()
                });
            }
            return Self::initial(self.schedule_id, revision, next)
                .ok_or_else(|| InvalidFlow.into());
        }
        let old = task
            .get("steps")
            .and_then(Value::as_array)
            .ok_or(InvalidFlow)?;
        let new = next
            .get("steps")
            .and_then(Value::as_array)
            .ok_or(InvalidFlow)?;
        if old.len() != self.node_ids.len() {
            return Err(InvalidFlow.into());
        }
        let step_kinds = step_kinds(next).ok_or(InvalidFlow)?;
        let node_ids = if let Some(order) = order {
            let expected = self.reordered_task(order, task)?;
            // The server's usual save path can normalize optional fields.
            // Never persist a layout for steps differing from that checked order.
            if crate::code_check::named_steps(&expected)["steps"] != next["steps"] {
                return Err(InvalidFlow.into());
            }
            order.node_ids.clone()
        } else if old == new || crate::code_check::named_steps(task)["steps"] == next["steps"] {
            // A normal save (including Pause) can name legacy outputs. Preserve
            // identity only when the whole normalized sequence still matches.
            self.node_ids.clone()
        } else {
            new.iter()
                .map(|step| {
                    let mut matches = old.iter().enumerate().filter(|(_, item)| *item == step);
                    if let Some((index, _)) = matches.next()
                        && matches.next().is_none()
                        && new.iter().filter(|item| *item == step).count() == 1
                    {
                        self.node_ids[index]
                    } else {
                        generate_uuid_v7()
                    }
                })
                .collect()
        };
        let positions = self
            .positions
            .iter()
            .filter(|p| node_ids.contains(&p.node_id))
            .cloned()
            .collect();
        Ok(Self {
            schedule_id: self.schedule_id,
            revision,
            node_ids,
            step_kinds,
            layout_revision: 0,
            positions,
        })
    }
}
