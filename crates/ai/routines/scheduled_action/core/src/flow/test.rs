use super::*;
use serde_json::json;

fn program() -> Value {
    json!({
        "steps": [
            {"type":"code","id":"first","title":"Find","source":"export async function main() { return 12 }"},
            {"type":"agent","model":"test","instructions":"Report the result"}
        ],
        "dangerously_operate_as_user":true,
        "sdk":"kept"
    })
}

fn point(node_id: Uuid) -> FlowPosition {
    FlowPosition {
        node_id,
        x: 10.5,
        y: -30.0,
    }
}

fn reversed(binding: &FlowBinding) -> FlowOrder {
    FlowOrder {
        expected_revision: binding.revision,
        expected_layout_revision: binding.layout_revision,
        node_ids: binding.node_ids.iter().rev().copied().collect(),
    }
}

#[test]
fn explicit_permutation_keeps_positions_and_hidden_configuration() {
    let task = program();
    let mut binding = FlowBinding::initial(generate_uuid_v7(), 7, &task).unwrap();
    binding
        .apply_layout(FlowLayoutUpdate {
            expected_revision: 7,
            expected_layout_revision: 0,
            positions: vec![point(binding.node_ids[0])],
        })
        .unwrap();
    let order = reversed(&binding);
    let next = binding.reordered_task(&order, &task).unwrap();
    assert_eq!(next["dangerously_operate_as_user"], true);
    assert_eq!(next["sdk"], "kept");
    assert_eq!(next["steps"][1], task["steps"][0]);
    let saved = binding.successor(&task, &next, Some(&order)).unwrap();
    assert_eq!(saved.node_ids, order.node_ids);
    assert_eq!(saved.positions, binding.positions);
    assert_eq!(saved.step_kinds, [FlowStepKind::Agent, FlowStepKind::Code]);
    assert_eq!((saved.revision, saved.layout_revision), (8, 0));
    assert_eq!((binding.revision, binding.layout_revision), (7, 1));
    assert!(binding.successor(&task, &task, Some(&order)).is_err());
    let data = serde_json::to_value(saved).unwrap();
    assert_eq!(data["stepKinds"], json!(["agent", "code"]));
    assert_eq!(data["positions"][0]["nodeId"], data["nodeIds"][1]);
    assert!(!data.to_string().contains("instructions"));
    assert!(!data.to_string().contains("source"));
}

#[test]
fn ordinary_save_reuses_only_unambiguous_unchanged_steps() {
    let task = program();
    let mut binding = FlowBinding::initial(generate_uuid_v7(), 1, &task).unwrap();
    binding.positions = binding.node_ids.iter().copied().map(point).collect();
    let [a, b] = [binding.node_ids[0], binding.node_ids[1]];
    let unchanged = binding.successor(&task, &task, None).unwrap();
    assert_eq!(unchanged.node_ids, [a, b]);
    let reversed = binding.reordered_task(&reversed(&binding), &task).unwrap();
    let saved = binding.successor(&task, &reversed, None).unwrap();
    assert_eq!(saved.node_ids, [b, a]);
    let mut changed = reversed.clone();
    changed["steps"][1]["source"] = json!("export async function main() { return 13 }");
    let saved = binding.successor(&task, &changed, None).unwrap();
    assert_eq!(saved.node_ids[0], b);
    assert_ne!(saved.node_ids[1], a);
    assert_eq!(saved.positions, [point(b)]);
    let duplicated = json!({"steps":[task["steps"][0],task["steps"][0]]});
    let saved = binding.successor(&task, &duplicated, None).unwrap();
    assert!(!saved.node_ids.contains(&a));
    assert_ne!(saved.node_ids[0], saved.node_ids[1]);
    assert!(saved.positions.is_empty());
}

#[test]
fn both_versions_are_fenced_and_bad_layout_never_mutates() {
    let mut binding = FlowBinding::initial(generate_uuid_v7(), 8, &program()).unwrap();
    let original = binding.clone();
    let p = point(binding.node_ids[0]);
    let update = |positions| FlowLayoutUpdate {
        expected_revision: 8,
        expected_layout_revision: 0,
        positions,
    };
    for bad in [
        vec![p.clone(), p.clone()],
        vec![point(generate_uuid_v7())],
        vec![FlowPosition {
            x: f64::NAN,
            ..p.clone()
        }],
        vec![FlowPosition {
            y: 1_000_001.0,
            ..p.clone()
        }],
    ] {
        assert!(
            binding
                .apply_layout(update(bad))
                .unwrap_err()
                .is::<InvalidFlow>()
        );
        assert_eq!(binding, original);
    }
    binding.apply_layout(update(vec![p])).unwrap();
    let conflict = binding
        .apply_layout(update(vec![]))
        .unwrap_err()
        .downcast::<FlowConflict>()
        .unwrap();
    assert_eq!(
        serde_json::to_value(conflict).unwrap(),
        json!({
            "expectedRevision":8, "actualRevision":8,
            "expectedLayoutRevision":0, "actualLayoutRevision":1
        })
    );
    assert!(binding.check_version(7, 1).is_err());
    binding
        .apply_layout(FlowLayoutUpdate {
            expected_revision: 8,
            expected_layout_revision: 1,
            positions: vec![],
        })
        .unwrap();
    assert!(binding.positions.is_empty());
    assert_eq!(binding.layout_revision, 2);
}

#[test]
fn reject_unknown_fields_duplicates_foreign_and_missing_ids() {
    let task = program();
    let binding = FlowBinding::initial(generate_uuid_v7(), 1, &task).unwrap();
    let mut order = reversed(&binding);
    let a = order.node_ids[0];
    for ids in [vec![a, a], vec![a, generate_uuid_v7()], vec![a], vec![]] {
        order.node_ids = ids;
        assert!(binding.reordered_task(&order, &task).is_err());
    }
    assert!(
        serde_json::from_value::<FlowOrder>(json!({
            "expectedRevision":1,"expectedLayoutRevision":0,"nodeIds":binding.node_ids,
            "update":{"enabled":true}
        }))
        .is_err()
    );
}

#[test]
fn synthesized_agent_is_not_a_program_to_reorder() {
    let task = json!({"model":"test","prompt":"prep","user_prompt":"now"});
    let binding = FlowBinding::initial(generate_uuid_v7(), 4, &task).unwrap();
    assert_eq!(binding.step_kinds, [FlowStepKind::Agent]);
    assert_eq!(
        binding.successor(&task, &task, None).unwrap().node_ids,
        binding.node_ids
    );
    assert!(binding.reordered_task(&reversed(&binding), &task).is_err());
    assert!(FlowBinding::initial(generate_uuid_v7(), 4, &json!({})).is_none());
}

#[test]
fn exactly_forty_top_level_steps_are_supported() {
    let step = program()["steps"][0].clone();
    let id = generate_uuid_v7();
    let task = |n| json!({"steps":vec![step.clone();n]});
    for n in [0, 41] {
        assert!(FlowBinding::initial(id, 1, &task(n)).is_none());
    }
    let binding = FlowBinding::initial(id, 1, &task(40)).unwrap();
    assert_eq!(binding.node_ids.iter().collect::<HashSet<_>>().len(), 40);
}

#[test]
fn legacy_duplicate_titles_keep_their_original_outputs_after_reorder() {
    let task = json!({
        "steps":[
            {"type":"code","title":"Find","source":"export async function main() { return 1 }","summary":""},
            {"type":"code","title":"Find","source":"export async function main() { return 2 }"},
            {"type":"code","id":"report","title":"Report","source":"export async function main({steps}) { return steps.find }"}
        ],
        "future_setting":{"preserve":true}
    });
    let map = FlowBinding::initial(generate_uuid_v7(), 1, &task).unwrap();
    let mut order = FlowOrder {
        expected_revision: 1,
        expected_layout_revision: 0,
        node_ids: map.node_ids.clone(),
    };
    order.node_ids.swap(0, 1);
    let next = map.reordered_task(&order, &task).unwrap();
    assert_eq!(next["steps"][0]["id"], "find_2");
    assert_eq!(next["steps"][0]["source"], task["steps"][1]["source"]);
    assert_eq!(next["steps"][1]["id"], "find");
    assert_eq!(next["steps"][1]["source"], task["steps"][0]["source"]);
    assert_eq!(next["steps"][1]["summary"], "");
    assert_eq!(next["steps"][2], task["steps"][2]);
    assert_eq!(next["future_setting"], task["future_setting"]);
    assert!(task["steps"][0].get("id").is_none());
    let saved = map.successor(&task, &next, Some(&order)).unwrap();
    assert_eq!(saved.node_ids, order.node_ids);
}

#[test]
fn naming_legacy_outputs_on_pause_keeps_the_layout() {
    let task = json!({
        "steps": [
            {"type":"code","title":"Find","source":"export async function main() { return 1 }"},
            {"type":"code","title":"Find","source":"export async function main() { return 2 }"}
        ]
    });
    let mut map = FlowBinding::initial(generate_uuid_v7(), 1, &task).unwrap();
    map.positions.push(point(map.node_ids[1]));
    let normalized = crate::code_check::named_steps(&task);
    assert_eq!(normalized["steps"][1]["id"], "find_2");
    let saved = map.successor(&task, &normalized, None).unwrap();
    assert_eq!(saved.node_ids, map.node_ids);
    assert_eq!(saved.positions, map.positions);
    assert_eq!(saved.revision, 2);
}
