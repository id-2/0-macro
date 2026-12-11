//! Unified diff fragment extraction for `rox.github-agent`.

use super::PackageError;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiffFragment {
    pub file_path: String,
    pub start_line: usize,
    pub end_line: usize,
    pub content: String,
}

/// Extracts lines within `[start_line, end_line]` (new-file line numbers) from a
/// unified diff patch, enforcing `max_lines`.
pub fn extract_diff_fragment(
    patch: &str,
    file_path: &str,
    start_line: usize,
    end_line: usize,
    max_lines: usize,
) -> Result<DiffFragment, PackageError> {
    if start_line == 0 || end_line < start_line {
        return Err(PackageError::new(
            "invalid_input",
            "endLine must be >= startLine and >= 1",
        ));
    }
    let span = end_line - start_line + 1;
    if span > max_lines {
        return Err(PackageError::new(
            "invalid_input",
            format!("selected diff range exceeds max-diff-lines ({max_lines})"),
        ));
    }

    let mut current_new_line: usize = 0;
    let mut in_hunk = false;
    let mut selected: Vec<String> = Vec::new();

    for line in patch.lines() {
        if let Some(new_start) = parse_hunk_new_start(line) {
            current_new_line = new_start;
            in_hunk = true;
            continue;
        }
        if !in_hunk {
            continue;
        }
        if line.starts_with('-') {
            if current_new_line >= start_line && current_new_line <= end_line {
                selected.push(line.to_owned());
            }
        } else if line.starts_with('+') || line.starts_with(' ') {
            if current_new_line >= start_line && current_new_line <= end_line {
                selected.push(line.to_owned());
            }
            current_new_line += 1;
        }
    }

    if selected.is_empty() {
        return Err(PackageError::new(
            "item_not_found",
            format!("no diff lines found for {file_path}:{start_line}-{end_line}"),
        ));
    }

    Ok(DiffFragment {
        file_path: file_path.to_owned(),
        start_line,
        end_line,
        content: selected.join("\n"),
    })
}

fn parse_hunk_new_start(line: &str) -> Option<usize> {
    if !line.starts_with("@@") {
        return None;
    }
    let plus_idx = line.find('+')?;
    let rest = &line[plus_idx + 1..];
    let end = rest.find([',', ' ', '@']).unwrap_or(rest.len());
    rest[..end].parse::<usize>().ok()
}
