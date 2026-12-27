use super::*;

fn option(id: &str, kind: SessionConfigKind) -> SessionConfigOption {
    SessionConfigOption {
        id: id.into(),
        name: id.into(),
        description: None,
        category: None,
        kind,
    }
}

fn select(id: &str, value: &str) -> SessionConfigOption {
    option(
        id,
        SessionConfigKind::Select {
            current_value: value.into(),
            options: Vec::new(),
        },
    )
}

#[test]
fn only_the_processing_setting_pins_a_conversation() {
    let model = select("model", "pinned");

    assert_eq!(
        pinned(&[model.clone(), select("processing", "pinned")]),
        Some(true)
    );
    assert_eq!(
        pinned(&[model.clone(), select("processing", "helpers")]),
        Some(false)
    );
    assert_eq!(pinned(&[model]), None);
}
