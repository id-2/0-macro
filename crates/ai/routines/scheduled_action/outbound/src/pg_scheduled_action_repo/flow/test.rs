use super::super::test::{USER_A, insert_user, sample_action, test_repo, user_owner};
use super::*;
use rox_db_migrator::ROX_DB_MIGRATIONS;
use scheduled_action_core::flow::{FlowConflict, FlowPosition};
use scheduled_action_core::ports::ScheduledActionRepo;
use serde_json::json;

fn program() -> Value {
    json!({"steps":[
        {"type":"code","title":"Count","id":"count","source":"export async function main() { return 1 }"},
        {"type":"agent","model":"test","instructions":"Summarize"}
    ]})
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn first_open_and_simultaneous_layout_writes_converge(pool: PgPool) {
    insert_user(&pool, USER_A).await;
    let repo = test_repo(pool.clone());
    let mut action = sample_action(user_owner(USER_A), "map");
    action.task = program();
    let created = repo.create_action(action, None).await.unwrap();
    let id = created.id.unwrap();
    // Simulate a routine created on a replica predating this migration.
    assert_eq!(
        sqlx::query!(
            "DELETE FROM scheduled_action_flow WHERE schedule_id = $1",
            id
        )
        .execute(&pool)
        .await
        .unwrap()
        .rows_affected(),
        1
    );
    let (a, b) = tokio::join!(repo.get_flow(id, None), repo.get_flow(id, None));
    let map = a.unwrap();
    assert_eq!(map, b.unwrap());
    assert_eq!(map.step_kinds, [FlowStepKind::Code, FlowStepKind::Agent]);
    let update = FlowLayoutUpdate {
        expected_revision: map.revision,
        expected_layout_revision: map.layout_revision,
        positions: vec![FlowPosition {
            node_id: map.node_ids[0],
            x: 50.5,
            y: -10.0,
        }],
    };
    let (a, b) = tokio::join!(
        repo.set_flow_layout(id, update.clone()),
        repo.set_flow_layout(id, update)
    );
    let (saved, error) = match (a, b) {
        (Ok(map), Err(error)) | (Err(error), Ok(map)) => (map, error),
        other => panic!("expected one successful write and one conflict, got {other:?}"),
    };
    assert_eq!(
        error
            .downcast_ref::<FlowConflict>()
            .unwrap()
            .actual_layout_revision,
        1
    );
    assert_eq!(repo.get_flow(id, None).await.unwrap(), saved);
    let stored = repo.get_action(&id).await.unwrap().unwrap();
    assert_eq!(
        stored.configuration_revision,
        created.configuration_revision
    );
    assert_eq!(stored.updated_at, created.updated_at);
    assert_eq!(stored.task, created.task);
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn stale_order_rolls_back_and_fresh_order_keeps_history(pool: PgPool) {
    insert_user(&pool, USER_A).await;
    let repo = test_repo(pool.clone());
    let mut action = sample_action(user_owner(USER_A), "order");
    action.enabled = false;
    action.task = program();
    let mut action = repo.create_action(action, None).await.unwrap();
    let id = action.id.unwrap();
    let map = repo.get_flow(id, None).await.unwrap();
    let mut order = FlowOrder {
        expected_revision: map.revision,
        expected_layout_revision: map.layout_revision,
        node_ids: map.node_ids.iter().rev().copied().collect(),
    };
    action.configuration_revision = action.configuration_revision.next().unwrap();
    action.task = map.reordered_task(&order, &action.task).unwrap();
    let latest = repo
        .set_flow_layout(
            id,
            FlowLayoutUpdate {
                expected_revision: map.revision,
                expected_layout_revision: 0,
                positions: vec![FlowPosition {
                    node_id: map.node_ids[0],
                    x: 1.0,
                    y: 2.0,
                }],
            },
        )
        .await
        .unwrap();
    let error = repo
        .update_ordered_action(action.clone(), None, order.clone())
        .await
        .unwrap_err();
    assert!(error.is::<FlowConflict>());
    assert_eq!(repo.get_action(&id).await.unwrap().unwrap().task, program());
    assert!(
        repo.get_flow(id, Some(2))
            .await
            .unwrap_err()
            .is::<ActionPolicyError>()
    );
    order.expected_layout_revision = 1;
    let mut saved = repo
        .update_ordered_action(action, None, order.clone())
        .await
        .unwrap();
    let reordered = repo.get_flow(id, None).await.unwrap();
    assert_eq!(reordered.node_ids, order.node_ids);
    assert_eq!(
        reordered.step_kinds,
        [FlowStepKind::Agent, FlowStepKind::Code]
    );
    assert_eq!(reordered.positions, latest.positions);
    assert_eq!(reordered.layout_revision, 0);
    assert_eq!(reordered.revision, saved.configuration_revision.get());
    assert_eq!(repo.get_flow(id, Some(1)).await.unwrap(), latest);
    // Simulate a list editor putting both original steps back without IDs.
    saved.task = program();
    saved.configuration_revision = saved.configuration_revision.next().unwrap();
    repo.update_action(saved, None, None).await.unwrap();
    assert_eq!(
        repo.get_flow(id, None).await.unwrap().node_ids,
        map.node_ids
    );
    assert_eq!(repo.get_flow(id, Some(2)).await.unwrap(), reordered);
    repo.delete_action(&id).await.unwrap();
    assert_eq!(
        sqlx::query_scalar!(
            "SELECT COUNT(*) FROM scheduled_action_flow_node WHERE schedule_id = $1",
            id
        )
        .fetch_one(&pool)
        .await
        .unwrap(),
        Some(0)
    );
}

#[sqlx::test(migrator = "ROX_DB_MIGRATIONS")]
async fn locked_stored_activation_blocks_an_order_even_if_payload_is_disabled(pool: PgPool) {
    insert_user(&pool, USER_A).await;
    let repo = test_repo(pool);
    let mut active = sample_action(user_owner(USER_A), "active");
    active.task = program();
    let mut replacement = repo.create_action(active, None).await.unwrap();
    let id = replacement.id.unwrap();
    let map = repo.get_flow(id, None).await.unwrap();
    let order = FlowOrder {
        expected_revision: map.revision,
        expected_layout_revision: 0,
        node_ids: map.node_ids.iter().rev().copied().collect(),
    };
    replacement.enabled = false;
    replacement.configuration_revision = replacement.configuration_revision.next().unwrap();
    replacement.task = map.reordered_task(&order, &replacement.task).unwrap();
    let error = repo
        .update_ordered_action(replacement, None, order)
        .await
        .unwrap_err();
    assert!(matches!(
        error.downcast_ref(),
        Some(ActionPolicyError::UpdateConflict)
    ));
    assert_eq!(repo.get_flow(id, None).await.unwrap(), map);
    let current = repo.get_action(&id).await.unwrap().unwrap();
    assert!(current.enabled);
    assert_eq!(current.task, program());
}
