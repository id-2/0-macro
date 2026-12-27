use super::*;

/// The ids depend on nothing but the seed and the document's name: two
/// signups, even by the same account, get unrelated ids, and the names alone
/// give nothing away.
#[test]
fn ids_differ_between_seeds_and_between_documents() {
    let first = uuid::Uuid::new_v4();
    let second = uuid::Uuid::new_v4();
    let names = STARTER_TASKS
        .iter()
        .map(|task| task.name)
        .chain([HOW_TO_GUIDE_NAME]);
    let mut ids = std::collections::HashSet::new();
    for name in names {
        assert!(ids.insert(starter_doc_id(&first, name)), "{name}");
        assert!(ids.insert(starter_doc_id(&second, name)), "{name}");
    }
    assert_eq!(ids.len(), 2 * (STARTER_TASKS.len() + 1));
}

#[test]
fn starter_documents_use_rox_branding() {
    assert_eq!(HOW_TO_GUIDE_NAME, "Rox how to guide");
    assert!(
        !HOW_TO_GUIDE_TEMPLATE.contains("Macro"),
        "starter guide template must not use the legacy product name"
    );
    for task in &STARTER_TASKS {
        assert!(
            !task.name.contains("Macro"),
            "starter task title {:?} must not use the legacy product name",
            task.name
        );
        assert!(
            !task.template.contains("Macro"),
            "starter task template for {:?} must not use the legacy product name",
            task.name
        );
    }
}
