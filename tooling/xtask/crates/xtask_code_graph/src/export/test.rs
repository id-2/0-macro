use super::*;
use crate::fixture::{self, SERVICE};

#[test]
fn equal_files_give_equal_bytes() {
    let files = fixture::files(&[]);

    let first = lines(&fixture::linked(&files)).expect("the graph writes");
    let second = lines(&fixture::linked(&files)).expect("the graph writes");

    assert_eq!(sha256(&first), sha256(&second));
}

#[test]
fn a_changed_call_changes_the_graph() {
    let text = fixture::edited(SERVICE, "self.notes.delete(id);", "");
    let before = lines(&fixture::linked(&fixture::files(&[]))).expect("the graph writes");
    let after = lines(&fixture::linked(&fixture::files(&[(SERVICE, &text)])));

    assert_ne!(sha256(&before), sha256(&after.expect("the graph writes")));
}
