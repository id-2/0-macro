use super::*;

#[test]
fn an_original_is_returned_only_when_its_recorded_bytes_match() {
    use email_core::message_source::StoredMessageSource;
    use sha2::{Digest, Sha256};

    let original = b"Subject: Original\r\n\r\nArchive bytes\r\n".to_vec();
    let blob = StoredMessageSource {
        key: "mail-import/original.eml".to_owned(),
        sha256: format!("{:x}", Sha256::digest(&original)),
        size: original.len() as i64,
    };
    assert_eq!(verified_source(original.clone(), &blob).unwrap(), original);
    let mut changed = original.clone();
    changed[0] ^= 1;
    assert!(matches!(
        verified_source(changed, &blob),
        Err(AttachmentError::Infrastructure)
    ));
    assert!(matches!(
        verified_source(original[..original.len() - 1].to_vec(), &blob),
        Err(AttachmentError::Infrastructure)
    ));
}

#[test]
fn oversized_provider_content_preserves_its_permanent_content_limit() {
    let provider =
        crate::outbound::email_api::imap::error(imap_engine_core::models::Error::MessageTooLarge);
    assert!(!provider.is_transient());
    assert!(matches!(
        provider_error(provider),
        AttachmentError::ContentTooLarge
    ));
}
