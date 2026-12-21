//! Server entry table wiring all 47 server-backed extension modules.

include!("entries.generated.rs");

#[cfg(test)]
mod test {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn server_entries_are_sorted_unique_and_complete() {
        assert_eq!(SERVER_ENTRIES.len(), 47);
        let ids: BTreeSet<&str> = SERVER_ENTRIES.iter().map(|e| e.package_id).collect();
        let mods: BTreeSet<&str> = SERVER_ENTRIES.iter().map(|e| e.module).collect();
        assert_eq!(ids.len(), 47);
        assert_eq!(mods.len(), 47);
        for pair in SERVER_ENTRIES.windows(2) {
            assert!(pair[0].package_id < pair[1].package_id);
        }
        assert!(find_server_entry("rox.work-progress").is_some());
        assert!(find_server_entry("rox.interactive-answers").is_some());
        assert!(find_server_entry("rox.agent-session-inspector").is_some());
        assert!(find_server_entry("rox.ext-catalog-sources").is_some());
    }
}
