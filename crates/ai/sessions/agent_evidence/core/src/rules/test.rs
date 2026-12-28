use super::*;
use agent_changes_core::model::FileChangeKind;

fn changed(path: &str, previous: Option<&str>) -> ChangedFile {
    ChangedFile {
        path: path.to_owned(),
        previous_path: previous.map(str::to_owned),
        kind: FileChangeKind::Modified,
        additions: 1,
        deletions: 1,
        binary: false,
        patch_omitted: false,
    }
}

#[test]
fn instructions_and_checks_are_rules_and_ordinary_code_is_not() {
    for path in [
        "AGENTS.md",
        "apps/web/Claude.md",
        ".agents/rules/rust/db.md",
        "packages/a/.claude/settings.json",
        ".claude",
        ".github/workflows/ci.yml",
        ".github/CODEOWNERS",
        "checks/run.py",
        "Justfile",
        "apps/web/biome.json",
        ".config/nextest.toml",
        "apps/web/vitest.config.ts",
        "apps/web/tests/mobile.playwright.config.ts",
        "packages/a/vitest.transport.config.ts",
    ] {
        assert!(is_rule(path), "{path}");
    }
    for path in [
        "src/lib.rs",
        "src/checks/mod.rs",
        "docs/agents.md.txt",
        "crates/rules/src/lib.rs",
        "src/service/test.rs",
        "src/app.config.ts",
        "src/vitest.config-reader.test.ts",
    ] {
        assert!(!is_rule(path), "{path}");
    }
}

#[test]
fn moving_a_rule_away_changes_it() {
    for rule in ["CLAUDE.md", "vitest.config.ts", ".config/nextest.toml"] {
        let files = [changed("docs/old.md", Some(rule))];
        assert_eq!(
            rule_changes(&files, false),
            RuleChanges::Changed {
                paths: vec!["docs/old.md".to_owned()]
            },
            "{rule}"
        );
    }
}

#[test]
fn a_cut_diff_without_rules_in_it_proves_nothing() {
    let files = [changed("src/lib.rs", None)];
    assert_eq!(rule_changes(&files, false), RuleChanges::Unchanged);
    assert_eq!(rule_changes(&files, true), RuleChanges::Unknown);
}
