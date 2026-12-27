use serde_json::{Value, json};

use super::*;
use crate::program_runner::test::action;

fn code() -> Value {
    json!({ "type": "code", "id": "count", "title": "Count invoices", "source": "export async function main() {}" })
}

fn agent() -> Value {
    json!({ "type": "agent", "model": "m", "instructions": "Write the summary" })
}

fn off(steps: Value) -> ScheduledAction {
    ScheduledAction {
        enabled: false,
        ..action(json!({ "steps": steps }))
    }
}

fn refusal<T: std::fmt::Debug>(result: Result<T>) -> String {
    let error = result.unwrap_err();
    let refusal: &ActionPolicyError = error.downcast_ref().unwrap();
    format!("{refusal:?}")
}

fn confirm(plan: RoutinePlan) -> ConfirmRoutinePlan {
    ConfirmRoutinePlan {
        version: plan.version,
        confirmation_id: plan.confirmation_id,
    }
}

#[test]
fn a_plan_is_code_whose_output_an_agent_reads_in_a_routine_that_is_off() {
    let plan = RoutinePlan::of(&off(json!([code(), agent()]))).unwrap();
    assert_eq!(plan.first.title, "Count invoices");
    assert_eq!(plan.second.instructions, "Write the summary");

    for steps in [
        json!([agent()]),
        json!([code()]),
        json!([agent(), code()]),
        json!([code(), code(), agent()]),
    ] {
        assert_eq!(refusal(RoutinePlan::of(&off(steps))), "PlanUnsupported");
    }
    let on = action(json!({ "steps": [code(), agent()] }));
    assert_eq!(refusal(RoutinePlan::of(&on)), "PlanOfActiveRoutine");
}

#[test]
fn a_confirmation_holds_only_for_what_was_shown() {
    let mut routine = off(json!([code(), agent()]));
    let first = RoutinePlan::of(&routine).unwrap();
    let second = RoutinePlan::of(&routine).unwrap();
    // Shown again, it is the same plan and another confirmation.
    assert_eq!(first.version, second.version);
    assert_ne!(first.confirmation_id, second.confirmation_id);
    let confirmed = confirm(first);
    confirmed.check(&routine).unwrap();

    routine.name = "Renamed".into();
    confirmed.check(&routine).unwrap();
    routine.task["steps"][1]["instructions"] = json!("Send it to everyone");
    assert_eq!(refusal(confirmed.check(&routine)), "PlanChanged");
}
