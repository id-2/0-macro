use super::*;

#[test]
fn starts_with_notes_and_survives_a_round_trip() {
    let choice = Choice::default()
        .with(Module::Search)
        .holding(ServiceId::Links);
    assert_eq!(Choice::parse(&choice.render()), Ok(choice));
    assert_eq!(
        Choice::default().modules(),
        &BTreeSet::from([Module::Notes])
    );
}

#[test]
fn notes_cannot_be_turned_off_even_in_the_file() {
    assert_eq!(
        Choice::default().without(Module::Notes),
        Err(ChoiceError::NotesAreRequired)
    );
    let edited = Choice::parse(r#"{"schema":1,"modules":["search"]}"#).unwrap();
    assert!(edited.modules().contains(&Module::Notes));
}

#[test]
fn a_file_of_a_newer_version_is_refused_and_named_so() {
    let newer = r#"{"schema":2,"modules":["notes","whiteboards"],"more":true}"#;
    assert_eq!(Choice::parse(newer), Err(ChoiceError::NewerSchema(2)));
    assert!(matches!(
        Choice::parse("{"),
        Err(ChoiceError::Unreadable(_))
    ));
}

#[test]
fn a_storage_mode_in_this_file_is_refused() {
    let mixed = r#"{"schema":1,"modules":["notes"],"mode":"cloud"}"#;
    assert!(matches!(
        Choice::parse(mixed),
        Err(ChoiceError::Unreadable(_))
    ));
}
