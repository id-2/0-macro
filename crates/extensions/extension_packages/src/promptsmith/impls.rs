use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::fmt;

pub const PACKAGE_ID: &str = "rox.promptsmith";
pub const VERSION: &str = "0.1.0";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PackageError {
    pub code: &'static str,
    pub detail: String,
}

impl PackageError {
    pub fn new(code: &'static str, detail: impl Into<String>) -> Self {
        Self {
            code,
            detail: detail.into(),
        }
    }
}

impl fmt::Display for PackageError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code, self.detail)
    }
}

impl std::error::Error for PackageError {}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PromptTone {
    Concise,
    Technical,
    #[default]
    Structured,
    Strict,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LintHint {
    pub code: String,
    pub severity: String,
    pub excerpt: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RefinementResult {
    pub original: String,
    pub refined: String,
    pub tone: PromptTone,
    pub hints: Vec<LintHint>,
    pub patch: String,
    pub additions: usize,
    pub deletions: usize,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct RefineInput {
    prompt: String,
    #[serde(default)]
    tone: PromptTone,
}

fn contains_any_word(lower: &str, terms: &[&str]) -> Option<String> {
    terms.iter().find_map(|term| {
        if lower.contains(term) {
            Some((*term).to_owned())
        } else {
            None
        }
    })
}

pub fn analyze_prompt(input: &str) -> Vec<LintHint> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Vec::new();
    }
    let lower = trimmed.to_ascii_lowercase();
    let mut hints = Vec::new();

    let vague_terms = [
        "better",
        "good",
        "nice",
        "improve",
        "stuff",
        "things",
        "somehow",
        "maybe",
        "kind of",
        "sort of",
        "fix it",
        "make it work",
    ];
    if let Some(excerpt) = contains_any_word(&lower, &vague_terms) {
        hints.push(LintHint {
            code: "vague_verb".to_owned(),
            severity: "warn".to_owned(),
            excerpt,
        });
    }

    let acceptance_terms = [
        "accept",
        "criteria",
        "verify",
        "verified",
        "test",
        "pass",
        "expected",
        "must",
        "done when",
        "exit 0",
        "assert",
    ];
    let has_acceptance = contains_any_word(&lower, &acceptance_terms).is_some();
    if !has_acceptance {
        hints.push(LintHint {
            code: "missing_acceptance".to_owned(),
            severity: "warn".to_owned(),
            excerpt: trimmed.chars().take(48).collect(),
        });
    }

    let scope_terms = [
        "file",
        "path",
        "module",
        "package",
        "crate",
        "component",
        "function",
        "endpoint",
        "line",
        "src/",
        "apps/",
        "crates/",
    ];
    let has_scope = contains_any_word(&lower, &scope_terms).is_some();
    if !has_scope {
        hints.push(LintHint {
            code: "ambiguous_scope".to_owned(),
            severity: "warn".to_owned(),
            excerpt: trimmed.chars().take(48).collect(),
        });
    }

    let output_terms = [
        "output", "return", "respond", "format", "json", "markdown", "diff", "summary", "list",
        "table",
    ];
    if contains_any_word(&lower, &output_terms).is_none() {
        hints.push(LintHint {
            code: "missing_output_format".to_owned(),
            severity: "info".to_owned(),
            excerpt: trimmed.chars().take(48).collect(),
        });
    }

    hints
}

fn build_patch(original: &str, refined: &str) -> (String, usize, usize) {
    let old_lines: Vec<&str> = if original.is_empty() {
        Vec::new()
    } else {
        original.lines().collect()
    };
    let new_lines: Vec<&str> = if refined.is_empty() {
        Vec::new()
    } else {
        refined.lines().collect()
    };
    let mut lines = vec![
        "diff --git a/prompt.md b/prompt.md".to_owned(),
        "--- a/prompt.md".to_owned(),
        "+++ b/prompt.md".to_owned(),
        format!("@@ -1,{} +1,{} @@", old_lines.len(), new_lines.len()),
    ];
    for line in &old_lines {
        lines.push(format!("-{line}"));
    }
    for line in &new_lines {
        lines.push(format!("+{line}"));
    }
    (lines.join("\n"), new_lines.len(), old_lines.len())
}

pub fn refine_prompt(prompt: &str, tone: PromptTone) -> Result<RefinementResult, PackageError> {
    let original = prompt.trim();
    if original.is_empty() {
        return Err(PackageError::new(
            "invalid_input",
            "prompt must not be empty",
        ));
    }
    if original.chars().count() > 8000 {
        return Err(PackageError::new(
            "invalid_input",
            "prompt exceeds 8000 characters",
        ));
    }

    let hints = analyze_prompt(original);
    let missing_scope = hints.iter().any(|h| h.code == "ambiguous_scope");
    let missing_acceptance = hints.iter().any(|h| h.code == "missing_acceptance");
    let missing_output = hints.iter().any(|h| h.code == "missing_output_format");

    let refined = match tone {
        PromptTone::Concise => {
            if missing_acceptance {
                format!("{original} Verify with targeted checks before finishing.")
            } else {
                original.to_owned()
            }
        }
        PromptTone::Technical => {
            let mut parts = vec![format!("Goal: {original}")];
            if missing_scope {
                parts.push("Scope: specify target files and symbols before editing.".to_owned());
            }
            if missing_acceptance {
                parts.push("Verification: run scoped tests and report exit codes.".to_owned());
            }
            parts.join("\n")
        }
        PromptTone::Structured => {
            let mut parts = vec![
                "## Objective".to_owned(),
                original.to_owned(),
                "## Scope".to_owned(),
                if missing_scope {
                    "List exact files or modules to modify; leave unrelated code untouched."
                        .to_owned()
                } else {
                    "Keep edits inside the named target files.".to_owned()
                },
                "## Acceptance criteria".to_owned(),
                if missing_acceptance {
                    "Verify expected behavior and report concrete command evidence.".to_owned()
                } else {
                    "Confirm every stated criterion passes.".to_owned()
                },
            ];
            if missing_output {
                parts.push("## Output".to_owned());
                parts.push("Return a concise summary with changed paths.".to_owned());
            }
            parts.join("\n")
        }
        PromptTone::Strict => vec![
            format!("Task: {original}"),
            if missing_scope {
                "Constraint: confirm exact target paths before making changes.".to_owned()
            } else {
                "Constraint: restrict edits strictly to the named paths.".to_owned()
            },
            if missing_acceptance {
                "Gate: run targeted checks and report exact pass or fail results.".to_owned()
            } else {
                "Gate: satisfy every explicit acceptance criterion.".to_owned()
            },
            if missing_output {
                "Report: output changed paths, commands, and remaining risks only.".to_owned()
            } else {
                "Report: follow the requested output format strictly.".to_owned()
            },
        ]
        .join("\n"),
    };

    let (patch, additions, deletions) = build_patch(original, &refined);
    Ok(RefinementResult {
        original: original.to_owned(),
        refined,
        tone,
        hints,
        patch,
        additions,
        deletions,
    })
}

pub struct Promptsmith;

impl Promptsmith {
    pub const HANDLERS: &'static [&'static str] = &["toolRefine"];

    pub fn call_tool(contribution_id: &str, input: &Value) -> Result<Value, PackageError> {
        if contribution_id != "refine" {
            return Err(PackageError::new(
                "not_found",
                format!("unknown tool {contribution_id}"),
            ));
        }
        let parsed: RefineInput = serde_json::from_value(input.clone())
            .map_err(|err| PackageError::new("invalid_input", err.to_string()))?;
        let result = refine_prompt(&parsed.prompt, parsed.tone)?;
        Ok(json!(result))
    }
}
