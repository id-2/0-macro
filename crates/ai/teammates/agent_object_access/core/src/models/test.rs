use super::{AccessLevel, CharRange, EmailPart, FragmentSelector, ObjectKind, SelectorError};

#[test]
fn levels_are_ordered_lowest_first() {
    let levels = [
        AccessLevel::Hidden,
        AccessLevel::Discover,
        AccessLevel::ReadMetadata,
        AccessLevel::ReadFragment,
        AccessLevel::ReadContent,
        AccessLevel::Modify,
    ];
    assert!(levels.windows(2).all(|pair| pair[0] < pair[1]));
    for level in levels {
        assert_eq!(AccessLevel::parse(level.as_str()), Some(level));
    }
}

#[test]
fn selectors_use_the_decided_wire_shapes() {
    let parse = |json: &str| serde_json::from_str::<FragmentSelector>(json);
    assert_eq!(
        parse(r#"{"part":"body"}"#).unwrap(),
        FragmentSelector::Email {
            part: EmailPart::Body,
            attachment_id: None
        }
    );
    assert_eq!(
        parse(r#"{"part":"attachment","attachment_id":"a1"}"#).unwrap(),
        FragmentSelector::Email {
            part: EmailPart::Attachment,
            attachment_id: Some("a1".to_owned())
        }
    );
    assert_eq!(
        parse(r#"{"range":{"start":3,"end":9}}"#).unwrap(),
        FragmentSelector::Document {
            range: CharRange { start: 3, end: 9 }
        }
    );
    assert!(parse(r#"{"part":"body","range":{"start":3,"end":9}}"#).is_err());
    assert!(parse(r#"{"part":"subject"}"#).is_err());
}

#[test]
fn selectors_must_fit_their_kind() {
    let body = FragmentSelector::Email {
        part: EmailPart::Body,
        attachment_id: None,
    };
    let range = |start, end| FragmentSelector::Document {
        range: CharRange { start, end },
    };
    assert_eq!(body.validate(ObjectKind::EmailMessage), Ok(()));
    assert_eq!(
        body.validate(ObjectKind::Document),
        Err(SelectorError::WrongKind)
    );
    assert_eq!(range(0, 1).validate(ObjectKind::Document), Ok(()));
    assert_eq!(
        range(0, 1).validate(ObjectKind::EmailMessage),
        Err(SelectorError::WrongKind)
    );
    assert_eq!(
        range(5, 5).validate(ObjectKind::Document),
        Err(SelectorError::Range)
    );
    assert_eq!(
        range(9, 5).validate(ObjectKind::Document),
        Err(SelectorError::Range)
    );
    assert_eq!(
        range(0, 100_001).validate(ObjectKind::Document),
        Err(SelectorError::Range)
    );
    for (part, attachment_id) in [
        (EmailPart::Attachment, None),
        (EmailPart::Attachment, Some(String::new())),
        (EmailPart::Body, Some("a1".to_owned())),
    ] {
        let selector = FragmentSelector::Email {
            part,
            attachment_id,
        };
        assert_eq!(
            selector.validate(ObjectKind::EmailMessage),
            Err(SelectorError::Attachment)
        );
    }
}

#[test]
fn metadata_allow_lists_carry_no_content() {
    for kind in [ObjectKind::EmailMessage, ObjectKind::Document] {
        let fields = kind.metadata_fields();
        for content in ["subject", "from", "sender", "body", "title", "name"] {
            assert!(!fields.contains(&content), "{kind:?} {content}");
        }
    }
}
