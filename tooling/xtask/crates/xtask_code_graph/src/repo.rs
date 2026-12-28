//! Reads revisions straight from git objects, so any commit can be graphed
//! without a checkout and uncommitted files never leak into a result.

use std::collections::{BTreeSet, HashMap};
use std::io::{BufRead, BufReader, Read, Write};
use std::path::PathBuf;
use std::process::{Command, Stdio};

use rootcause::{
    Report,
    prelude::{ResultExt, bail},
    report,
};

#[cfg(test)]
mod test;

pub struct Repo {
    root: PathBuf,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Blob {
    pub path: String,
    pub oid: String,
}

/// Inclusive line ranges a change touches on each side.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct FileChange {
    pub old_path: Option<String>,
    pub new_path: Option<String>,
    pub old_lines: Vec<(u32, u32)>,
    pub new_lines: Vec<(u32, u32)>,
}

impl FileChange {
    pub fn path(&self) -> &str {
        self.new_path
            .as_deref()
            .or(self.old_path.as_deref())
            .unwrap_or_default()
    }
}

pub struct Merge {
    pub tree: String,
    /// Files git cannot merge by itself.
    pub conflicts: BTreeSet<String>,
}

impl Repo {
    pub fn new(root: PathBuf) -> Self {
        Self { root }
    }

    fn git(&self, arguments: &[&str]) -> Result<String, Report> {
        let output = Command::new("git")
            .arg("-C")
            .arg(&self.root)
            .args(arguments)
            .output()
            .context("could not start git")?;

        if !output.status.success() {
            bail!(
                "git {} failed: {}",
                arguments.join(" "),
                String::from_utf8_lossy(&output.stderr).trim()
            );
        }

        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    }

    pub fn resolve(&self, revision: &str) -> Result<String, Report> {
        let commit = format!("{revision}^{{commit}}");
        let resolved = self.git(&["rev-parse", "--verify", "--end-of-options", &commit])?;
        Ok(resolved.trim().to_string())
    }

    pub fn merge_base(&self, left: &str, right: &str) -> Result<String, Report> {
        let base = self
            .git(&["merge-base", left, right])
            .attach("a shallow clone may lack the common commit; fetch more history")?;
        Ok(base.trim().to_string())
    }

    /// Regular files of a commit. Symlinks and submodules are left out: their
    /// targets are listed under their own paths.
    pub fn files(&self, commit: &str) -> Result<Vec<Blob>, Report> {
        let listing = self.git(&["ls-tree", "-r", "-z", commit])?;

        Ok(listing
            .split('\0')
            .filter_map(|entry| {
                let (meta, path) = entry.split_once('\t')?;
                let mut meta = meta.split(' ');
                let mode = meta.next()?;
                let oid = meta.nth(1)?;
                mode.starts_with("100").then(|| Blob {
                    path: path.to_string(),
                    oid: oid.to_string(),
                })
            })
            .collect())
    }

    /// Contents by object id. Files that are not UTF-8 are read lossily.
    pub fn read(&self, oids: &[String]) -> Result<HashMap<String, String>, Report> {
        let mut child = Command::new("git")
            .arg("-C")
            .arg(&self.root)
            .args(["cat-file", "--batch"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .context("could not start git cat-file")?;
        let mut input = child.stdin.take().ok_or_else(|| report!("no git stdin"))?;
        let output = child
            .stdout
            .take()
            .ok_or_else(|| report!("no git stdout"))?;

        let request = oids.join("\n") + "\n";
        let writer = std::thread::spawn(move || input.write_all(request.as_bytes()));

        let mut contents = HashMap::with_capacity(oids.len());
        let mut reader = BufReader::new(output);
        for oid in oids {
            let mut header = String::new();
            reader.read_line(&mut header)?;
            let size = header
                .trim()
                .rsplit(' ')
                .next()
                .and_then(|size| size.parse::<usize>().ok())
                .ok_or_else(|| report!("git object {oid} is missing"))?;

            // The object is followed by a newline.
            let mut bytes = vec![0; size + 1];
            reader.read_exact(&mut bytes)?;
            bytes.pop();
            contents.insert(oid.clone(), String::from_utf8_lossy(&bytes).into_owned());
        }

        writer
            .join()
            .map_err(|_| report!("the git input thread stopped"))??;
        child.wait()?;

        Ok(contents)
    }

    pub fn changes(&self, base: &str, head: &str) -> Result<Vec<FileChange>, Report> {
        let diff = self.git(&[
            "-c",
            "core.quotePath=false",
            "diff",
            "--no-color",
            "--no-ext-diff",
            "--src-prefix=a/",
            "--dst-prefix=b/",
            "-U0",
            "-M",
            base,
            head,
        ])?;
        Ok(parse_diff(&diff))
    }

    /// Merges two commits in the object store; no branch or file changes.
    pub fn merge(&self, left: &str, right: &str) -> Result<Merge, Report> {
        let output = Command::new("git")
            .arg("-C")
            .arg(&self.root)
            .args([
                "merge-tree",
                "--write-tree",
                "--name-only",
                "--no-messages",
                "-z",
            ])
            .args([left, right])
            .output()
            .context("could not start git")?;

        // 0 is a clean merge and 1 a conflicted one; the first name is the tree.
        if !matches!(output.status.code(), Some(0 | 1)) {
            bail!(
                "git merge-tree {left} {right} failed: {}",
                String::from_utf8_lossy(&output.stderr).trim()
            );
        }

        let text = String::from_utf8_lossy(&output.stdout);
        let mut names = text.split('\0').map(str::trim).filter(|n| !n.is_empty());
        Ok(Merge {
            tree: names.next().unwrap_or_default().to_string(),
            conflicts: names.map(str::to_string).collect(),
        })
    }

    /// A commit no branch holds: `tree` as the only change since `parent`.
    pub fn loose_commit(&self, tree: &str, parent: &str) -> Result<String, Report> {
        let commit = self.git(&[
            "-c",
            "user.name=code-graph",
            "-c",
            "user.email=code-graph@localhost",
            "-c",
            "commit.gpgsign=false",
            "commit-tree",
            tree,
            "-p",
            parent,
            "-m",
            "code-graph",
        ])?;
        Ok(commit.trim().to_string())
    }
}

pub fn parse_diff(diff: &str) -> Vec<FileChange> {
    let mut changes: Vec<FileChange> = Vec::new();
    // Body lines still owed by the current hunk; they may look like headers.
    let mut body = 0;

    for line in diff.lines() {
        if body > 0 && line.starts_with(['+', '-']) {
            body -= 1;
            continue;
        }

        if let Some(names) = line.strip_prefix("diff --git ") {
            let (old_path, new_path) = same_path(names);
            changes.push(FileChange {
                old_path,
                new_path,
                ..FileChange::default()
            });
            body = 0;
            continue;
        }

        let Some(change) = changes.last_mut() else {
            continue;
        };
        if let Some(path) = line.strip_prefix("--- ") {
            change.old_path = side(path, "a/");
        } else if let Some(path) = line.strip_prefix("+++ ") {
            change.new_path = side(path, "b/");
        } else if let Some(path) = line.strip_prefix("rename from ") {
            change.old_path = Some(path.to_string());
        } else if let Some(path) = line.strip_prefix("rename to ") {
            change.new_path = Some(path.to_string());
        } else if line.starts_with("new file mode") {
            change.old_path = None;
        } else if line.starts_with("deleted file mode") {
            change.new_path = None;
        } else if let Some(hunk) = line.strip_prefix("@@ ") {
            let mut parts = hunk.split(' ');
            let old = parts.next().and_then(|p| hunk_range(p, '-'));
            let new = parts.next().and_then(|p| hunk_range(p, '+'));
            if let (Some(old), Some(new)) = (old, new) {
                body = old.1 + new.1;
                change.old_lines.extend(lines(old));
                change.new_lines.extend(lines(new));
            }
        }
    }

    changes
}

/// `a/x b/x` when both names are equal; renames name their paths later.
fn same_path(names: &str) -> (Option<String>, Option<String>) {
    let half = names.len() / 2;
    let path = names
        .get(..half)
        .and_then(|old| old.strip_prefix("a/"))
        .map(str::to_string);
    (path.clone(), path)
}

fn side(path: &str, prefix: &str) -> Option<String> {
    // git ends a name that holds a space with a tab.
    path.trim_end_matches('\t')
        .strip_prefix(prefix)
        .map(str::to_string)
}

fn hunk_range(text: &str, sign: char) -> Option<(u32, u32)> {
    let text = text.strip_prefix(sign)?;
    match text.split_once(',') {
        Some((start, count)) => Some((start.parse().ok()?, count.parse().ok()?)),
        None => Some((text.parse().ok()?, 1)),
    }
}

fn lines((start, count): (u32, u32)) -> Option<(u32, u32)> {
    (count > 0).then(|| (start, start + count - 1))
}
