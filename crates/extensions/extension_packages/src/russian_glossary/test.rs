use super::*;

#[test]
fn acceptance_returns_original_and_russian_preserving_command_and_brand() {
    let store = LocalGlossaryStore::default();
    let res = RussianGlossary::lookup(
        &store,
        SourceKind::ExtensionDescription,
        "Run `rox sync --all` with GitHub.",
    )
    .unwrap();
    assert_eq!(res.status, "translated");
    assert_eq!(res.original, "Run `rox sync --all` with GitHub.");
    let ru = res.russian.unwrap();
    assert!(ru.contains("`rox sync --all`"));
    assert!(ru.contains("GitHub"));
}

#[test]
fn negative_excludes_logs_fields_messages_code_and_rejects_lost_fragment() {
    let mut store = LocalGlossaryStore::default();
    for kind in [
        SourceKind::Log,
        SourceKind::FieldValue,
        SourceKind::ChatMessage,
        SourceKind::CodeBlock,
    ] {
        let err = RussianGlossary::lookup(&store, kind, "Some sensitive text").unwrap_err();
        assert_eq!(err.code, "NOT_ELIGIBLE");
    }

    let lost = RussianGlossary::save_user_entry(
        &mut store,
        SourceKind::CommandTitle,
        "Run `rox sync --all` with GitHub.",
        "Запустите синхронизацию.",
    )
    .unwrap_err();
    assert_eq!(lost.code, "FRAGMENT_LOST");
}
