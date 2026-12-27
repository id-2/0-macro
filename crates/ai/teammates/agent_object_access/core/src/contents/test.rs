use super::*;

#[test]
fn a_range_counts_characters_and_stops_at_the_end() {
    let text = "a\u{e9}\u{4e16}b";
    let range = |start, end| CharRange { start, end };
    assert_eq!(select(text, range(1, 3)), "\u{e9}\u{4e16}");
    assert_eq!(select(text, range(3, 90)), "b");
    assert_eq!(select(text, range(4, 9)), "");
    assert_eq!(select(text, range(50, 90)), "");
}
