use super::*;
use crate::block_reasons::{BlockReason, BotRoutine, OwnerDecision};
use crate::confirmed_plan::{ConfirmRoutinePlan, RoutinePlan};

/// A routine of one code step and one Ask AI step that is off.
async fn two_step_routine(service: &TestService) -> Uuid {
    let mut routine = configuration(false);
    routine.enabled = false;
    let id = service
        .create_action(&user_principal(), routine)
        .await
        .unwrap()
        .id
        .unwrap();
    let mut actions = service.repo.actions.lock().unwrap();
    let stored = actions.iter_mut().find(|action| action.id == Some(id));
    stored.unwrap().task = json!({ "steps": [
        { "type": "code", "id": "count", "title": "Count", "source": "export async function main() {}" },
        { "type": "agent", "model": "m", "instructions": "Write the summary" },
    ] });
    id
}

fn confirm(plan: RoutinePlan) -> ConfirmRoutinePlan {
    ConfirmRoutinePlan {
        version: plan.version,
        confirmation_id: plan.confirmation_id,
    }
}

#[tokio::test]
async fn only_the_owner_themselves_starts_the_plan_they_were_shown() {
    let service = service(true);
    let id = two_step_routine(&service).await;
    let plan = service.get_plan(owner_receipt(id)).await.unwrap();
    assert!(service.executor.calls.lock().unwrap().is_empty());
    let confirmed = confirm(plan);

    for caller in [Requester::Credential, Requester::Program] {
        assert_policy(
            service
                .execute_plan(owner_receipt(id), confirmed.clone(), caller)
                .await,
            ActionPolicyError::NeedsOwner(OwnerDecision::RunRoutine),
        );
    }
    assert!(service.executor.confirmed.lock().unwrap().is_empty());

    service
        .execute_plan(owner_receipt(id), confirmed.clone(), Requester::Person)
        .await
        .unwrap();
    assert_eq!(
        *service.executor.confirmed.lock().unwrap(),
        [confirmed.confirmation_id]
    );
}

#[tokio::test]
async fn a_routine_changed_or_switched_on_since_starts_nothing() {
    let service = service(true);
    let id = two_step_routine(&service).await;
    let confirmed = confirm(service.get_plan(owner_receipt(id)).await.unwrap());
    let change = |change: fn(&mut ScheduledAction)| {
        let mut actions = service.repo.actions.lock().unwrap();
        change(
            actions
                .iter_mut()
                .find(|action| action.id == Some(id))
                .unwrap(),
        );
    };

    change(|action| action.enabled = true);
    assert_policy(
        service
            .execute_plan(owner_receipt(id), confirmed.clone(), Requester::Person)
            .await,
        ActionPolicyError::PlanOfActiveRoutine,
    );
    change(|action| {
        action.enabled = false;
        action.task["steps"][0]["source"] = json!("export async function main() { return 1 }");
    });
    assert_policy(
        service
            .execute_plan(owner_receipt(id), confirmed, Requester::Person)
            .await,
        ActionPolicyError::PlanChanged,
    );
    assert!(service.executor.confirmed.lock().unwrap().is_empty());
}

#[tokio::test]
async fn a_blocked_routine_says_what_blocks_it() {
    let service = service(true);
    let id = two_step_routine(&service).await;
    let confirmed = confirm(service.get_plan(owner_receipt(id)).await.unwrap());
    {
        let mut actions = service.repo.actions.lock().unwrap();
        let stored = actions.iter_mut().find(|action| action.id == Some(id));
        let mut bot = BotRoutine::new(bot_id::ROX_NEW_BOT_ID);
        bot.block_reasons = vec![BlockReason::BotPaused];
        stored.unwrap().bot = Some(bot);
    }

    assert_policy(
        service
            .execute_plan(owner_receipt(id), confirmed, Requester::Person)
            .await,
        ActionPolicyError::Blocked(vec![BlockReason::BotPaused]),
    );
    assert!(service.executor.confirmed.lock().unwrap().is_empty());
}
