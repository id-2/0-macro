//! Which changed files are the rules a result is judged by.

use agent_changes_core::model::ChangedFile;
use serde::{Deserialize, Serialize};

#[cfg(test)]
mod test;

/// Files that instruct agents or decide what is checked, wherever they are.
const RULE_FILES: &[&str] = &[
    "agents.md",
    "claude.md",
    "gemini.md",
    ".cursorrules",
    ".windsurfrules",
    "copilot-instructions.md",
    "codeowners",
    ".pre-commit-config.yaml",
    ".gitlab-ci.yml",
    // What the usual check commands run.
    "justfile",
    "makefile",
    "sgconfig.yml",
    "clippy.toml",
    ".clippy.toml",
    ".oxlintrc.json",
    "biome.json",
    "biome.jsonc",
    "nextest.toml",
    "pytest.ini",
    "deny.toml",
    "knip.ts",
];

/// Tools whose settings are in files such as `vitest.config.ts` and
/// `mobile.playwright.config.ts`.
const RULE_TOOLS: &[&str] = &["vitest", "playwright", "jest", "cypress", "eslint"];

/// Directories that hold such files, wherever they are.
const RULE_DIRECTORIES: &[&str] = &[
    ".agents",
    ".claude",
    ".codex",
    ".cursor",
    ".githooks",
    ".husky",
    ".circleci",
    ".buildkite",
];

/// Paths that hold them only at the top of a repository.
const RULE_PREFIXES: &[&str] = &[
    ".github/workflows/",
    ".github/actions/",
    "checks/",
    "rules/",
];

/// Rule files named in the log. The flag does not depend on this limit.
const MAX_PATHS: usize = 20;

/// Whether a result changed the rules it is judged by.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum RuleChanges {
    /// It did not.
    Unchanged,
    /// It did.
    Changed {
        /// The first files that did.
        paths: Vec<String>,
    },
    /// The diff was cut to fit, so nobody can tell.
    Unknown,
}

/// Look for rules among the changed `files`. `truncated` says some changes may
/// be missing from them.
#[must_use]
pub fn rule_changes(files: &[ChangedFile], truncated: bool) -> RuleChanges {
    let paths: Vec<String> = files
        .iter()
        .filter(|file| is_rule(&file.path) || file.previous_path.as_deref().is_some_and(is_rule))
        .take(MAX_PATHS)
        .map(|file| file.path.clone())
        .collect();
    if !paths.is_empty() {
        RuleChanges::Changed { paths }
    } else if truncated {
        RuleChanges::Unknown
    } else {
        RuleChanges::Unchanged
    }
}

fn is_rule(path: &str) -> bool {
    // A checkout on macOS or Windows reads `Claude.md` as `CLAUDE.md`.
    let path = path.to_ascii_lowercase();
    let (directories, name) = path.rsplit_once('/').unwrap_or(("", &path));
    RULE_FILES.contains(&name)
        || is_tool_config(name)
        || RULE_PREFIXES.iter().any(|prefix| path.starts_with(prefix))
        // The name too: `.agents` may itself be a symlink.
        || directories
            .split('/')
            .chain([name])
            .any(|part| RULE_DIRECTORIES.contains(&part))
}

fn is_tool_config(name: &str) -> bool {
    let mut parts = name.split('.');
    parts.clone().any(|part| part == "config") && parts.any(|part| RULE_TOOLS.contains(&part))
}
