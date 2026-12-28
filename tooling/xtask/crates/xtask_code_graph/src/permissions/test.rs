use super::*;
use crate::fixture::{self, MANIFEST};

const READ: &str = "\"capability\": \"documents.write\"";

#[test]
fn a_new_permission_is_explained_by_what_needs_it() {
    let mut before = fixture::files(&[]);
    before.remove(MANIFEST);
    let base = fixture::linked(&before);
    let files = fixture::files(&[]);
    let snapshot = fixture::snapshot(&files);
    let linked = fixture::linked(&files);
    let revision = Revision {
        snapshot: &snapshot,
        linked: &linked,
    };

    let found = changes(&base, &revision, Locale::En);

    assert_eq!(found.len(), 1);
    let report = found.first().expect("one extension");
    assert!(report.is_new);
    let permission = report.added.first().expect("one permission");
    assert_eq!(permission.capability, "documents.write");
    assert_eq!(permission.reason.as_deref(), Some("To tidy your notes."));
    let used = permission.used_by.first().expect("one use");
    assert_eq!(used.title.as_deref(), Some("Tidy notes"));
    assert_eq!(used.effects, ["sends_data:HTTP request (web)"]);
    assert_eq!(
        permission.warnings,
        ["tool tidy is declared read-only but needs documents.write"]
    );
}

#[test]
fn a_permission_nothing_needs_is_pointed_out() {
    let text = fixture::edited(MANIFEST, READ, "\"capability\": \"files.read\"");
    let files = fixture::files(&[(MANIFEST, &text)]);
    let snapshot = fixture::snapshot(&files);
    let linked = fixture::linked(&files);
    let revision = Revision {
        snapshot: &snapshot,
        linked: &linked,
    };
    let base = fixture::linked(&fixture::files(&[]));

    let found = changes(&base, &revision, Locale::En);

    let report = found.first().expect("one extension");
    assert_eq!(report.removed, ["documents.write"]);
    let permission = report.added.first().expect("one permission");
    assert_eq!(
        permission.warnings,
        ["no part of the extension declares that it needs this capability"]
    );
}

#[test]
fn an_unchanged_extension_is_not_reported() {
    let files = fixture::files(&[]);
    let snapshot = fixture::snapshot(&files);
    let linked = fixture::linked(&files);
    let revision = Revision {
        snapshot: &snapshot,
        linked: &linked,
    };

    assert_eq!(changes(&linked, &revision, Locale::En), []);
}

#[test]
fn a_removed_extension_gives_its_permissions_back() {
    let base = fixture::linked(&fixture::files(&[]));
    let mut files = fixture::files(&[]);
    files.remove(MANIFEST);
    let snapshot = fixture::snapshot(&files);
    let linked = fixture::linked(&files);
    let revision = Revision {
        snapshot: &snapshot,
        linked: &linked,
    };

    let found = changes(&base, &revision, Locale::En);

    let report = found.first().expect("one extension");
    assert!(report.is_removed);
    assert_eq!(report.removed, ["documents.write"]);
}

#[test]
fn a_manifest_that_does_not_parse_is_named() {
    let files = fixture::files(&[(MANIFEST, "{\"id\": \"rox.notes\", \"version\": 1}")]);
    let snapshot = fixture::snapshot(&files);
    let linked = fixture::linked(&files);
    let base = fixture::linked(&fixture::files(&[]));
    let revision = Revision {
        snapshot: &snapshot,
        linked: &linked,
    };

    // Not known is not the same as removed.
    assert_eq!(changes(&base, &revision, Locale::En), []);
    assert_eq!(Vec::from_iter(linked.unread_manifests), [MANIFEST]);
}
