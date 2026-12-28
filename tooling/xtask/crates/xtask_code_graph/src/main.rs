//! `cargo x code-graph <query>`
//!
//! Builds one graph of functions, routes, SDK methods, tests, tables, commands,
//! notifications, logs and extension permissions from committed files, and
//! answers questions about it. Every edge names the file and line it comes
//! from. Guide: `docs/development/code-graph.md`.

mod change;
mod coverage;
mod data;
mod export;
mod extract;
mod facts;
mod graph;
mod impact;
mod link;
mod overlap;
mod permissions;
mod repo;
mod report;
mod rules;
mod snapshot;
mod sql;
mod testing;
mod walk;

#[cfg(test)]
mod fixture;

use std::path::PathBuf;

use clap::{Args, Parser, Subcommand};
use rootcause::{Report, prelude::bail};
use serde::Serialize;

use impact::{Revision, TestAnswer};
use link::Linked;
use overlap::OverlapReport;
use permissions::Locale;
use repo::{FileChange, Repo};
use rules::Rules;
use snapshot::{FactCache, Snapshot};
use walk::Direction;

#[derive(Parser)]
#[command(
    name = "cargo x code-graph",
    about = "Explainable dependency graph of this repository"
)]
struct Cli {
    #[command(subcommand)]
    query: Query,
}

#[derive(Subcommand)]
enum Query {
    /// What a change reaches: tests, routes, commands, effects, unknown areas.
    Impact(Range),
    /// Which tests to run for a change, as commands.
    Tests(Range),
    /// Whether the graph finds the tests a finished change edited itself.
    Recall(Range),
    /// Where branches touch the same things.
    Overlap {
        /// Branch the work will be merged into.
        #[arg(long, default_value = "origin/main")]
        base: String,
        #[arg(required = true, num_args = 2..)]
        branches: Vec<String>,
        #[arg(long)]
        json: bool,
    },
    /// What new extension permissions open, and why they are asked for.
    Permissions {
        #[command(flatten)]
        range: Range,
        /// Explain every permission of one extension instead of a change.
        #[arg(long)]
        extension: Option<String>,
        /// Language of the author's texts.
        #[arg(long, value_enum, default_value = "en")]
        locale: Locale,
    },
    /// Everything known about one node; part of an id lists the matches.
    Explain {
        node: String,
        #[command(flatten)]
        at: At,
    },
    /// The surest chain of dependencies from one node to another.
    Path {
        from: String,
        to: String,
        #[command(flatten)]
        at: At,
    },
    /// What the graph covers and what it does not see.
    Coverage {
        #[command(flatten)]
        at: At,
    },
    /// Writes the whole graph as JSON lines with a manifest.
    Build {
        #[command(flatten)]
        at: At,
        #[arg(long)]
        out: PathBuf,
    },
}

#[derive(Args)]
struct Range {
    /// The change is counted from where `head` left this revision.
    #[arg(long, default_value = "origin/main")]
    base: String,
    #[arg(long, default_value = "HEAD")]
    head: String,
    #[arg(long)]
    json: bool,
}

#[derive(Args)]
struct At {
    #[arg(long, default_value = "HEAD")]
    rev: String,
    #[arg(long)]
    json: bool,
}

/// Loads revisions that share the facts of their unchanged files.
struct Loader {
    repo: Repo,
    rules: Rules,
    cache: FactCache,
}

struct Loaded {
    snapshot: Snapshot,
    linked: Linked,
}

/// Both sides of a change.
struct Pair {
    base: Loaded,
    head: Loaded,
}

impl Loader {
    fn load(&mut self, revision: &str) -> Result<Loaded, Report> {
        let commit = self.repo.resolve(revision)?;
        let snapshot = Snapshot::load(&self.repo, &commit, &mut self.cache)?;
        let linked = link::link(&snapshot, &self.rules)?;
        Ok(Loaded { snapshot, linked })
    }

    fn pair(&mut self, range: &Range) -> Result<Pair, Report> {
        let head = self.repo.resolve(&range.head)?;
        let base = self.repo.resolve(&range.base)?;
        let base = self.repo.merge_base(&base, &head)?;

        Ok(Pair {
            base: self.load(&base)?,
            head: self.load(&head)?,
        })
    }

    fn compare<T>(
        &mut self,
        range: &Range,
        answer: impl Fn(&Revision, &Revision, &[FileChange]) -> T,
    ) -> Result<T, Report> {
        let pair = self.pair(range)?;
        let changes = self
            .repo
            .changes(&pair.base.snapshot.commit, &pair.head.snapshot.commit)?;

        Ok(answer(
            &Revision {
                commit: &pair.base.snapshot.commit,
                linked: &pair.base.linked,
            },
            &Revision {
                commit: &pair.head.snapshot.commit,
                linked: &pair.head.linked,
            },
            &changes,
        ))
    }

    fn overlap(&mut self, base: &str, names: &[String]) -> Result<OverlapReport, Report> {
        let loaded = self.load(base)?;
        let commit = &loaded.snapshot.commit;
        let branches = names
            .iter()
            .map(|name| overlap::read_branch(&self.repo, &self.rules, &loaded.linked, commit, name))
            .collect::<Result<Vec<_>, _>>()?;

        overlap::report(&self.repo, &loaded.linked, commit, &branches)
    }
}

fn main() -> Result<(), Report> {
    let cli = Cli::parse();
    let mut loader = Loader {
        repo: Repo::new(xtask_paths::repo_root()),
        rules: Rules::load()?,
        cache: FactCache::new(),
    };

    match cli.query {
        Query::Impact(range) => {
            let found = loader.compare(&range, impact::impact)?;
            print(range.json, &found, report::impact)
        }
        Query::Tests(range) => {
            let found = loader.compare(&range, impact::impact)?;
            let answer = TestAnswer {
                tests: &found.tests,
                unknown: &found.unknown,
            };
            print(range.json, &answer, report::tests)
        }
        Query::Recall(range) => {
            let found = loader.compare(&range, impact::recall)?;
            print(range.json, &found, report::recall)
        }
        Query::Overlap {
            base,
            branches,
            json,
        } => {
            let found = loader.overlap(&base, &branches)?;
            print(json, &found, report::overlap)
        }
        Query::Permissions {
            range,
            extension: Some(id),
            locale,
        } => {
            let loaded = loader.load(&range.head)?;
            let revision = permissions::Revision {
                snapshot: &loaded.snapshot,
                linked: &loaded.linked,
            };
            let Some(found) = permissions::all(&revision, &id, locale) else {
                bail!("there is no extension {id} at {}", range.head);
            };
            let answer = permissions::Answer {
                extensions: vec![found],
                unread: loaded.linked.unread_manifests.clone(),
            };
            print(range.json, &answer, report::permissions)
        }
        Query::Permissions {
            range,
            extension: None,
            locale,
        } => {
            let pair = loader.pair(&range)?;
            let revision = permissions::Revision {
                snapshot: &pair.head.snapshot,
                linked: &pair.head.linked,
            };
            let answer = permissions::Answer {
                extensions: permissions::changes(&pair.base.linked, &revision, locale),
                unread: pair.head.linked.unread_manifests.clone(),
            };
            print(range.json, &answer, report::permissions)
        }
        Query::Explain { node, at } => {
            let loaded = loader.load(&at.rev)?;
            let found = report::explain(&loaded.linked, &node);
            print(at.json, &found, |lines| lines.join("\n"))
        }
        Query::Path { from, to, at } => {
            let loaded = loader.load(&at.rev)?;
            let graph = &loaded.linked.graph;
            let (Some(from), Some(to)) = (graph.find(&from), graph.find(&to)) else {
                bail!("no node has this id; `explain` lists ids that hold a text");
            };
            let reached = walk::reach(graph, [from], Direction::Dependencies, walk::is_code);
            if reached.cost(to).is_none() {
                bail!("no known chain of dependencies leads there");
            }
            print(at.json, &reached.explain(to), |lines| lines.join("\n"))
        }
        Query::Coverage { at } => {
            let loaded = loader.load(&at.rev)?;
            let found = coverage::coverage(&loaded.snapshot, &loaded.linked);
            print(at.json, &found, report::coverage)
        }
        Query::Build { at, out } => {
            let loaded = loader.load(&at.rev)?;
            let manifest = export::write(&loaded.snapshot, &loaded.linked, &out)?;
            print(at.json, &manifest, report::manifest)
        }
    }
}

fn print<T: Serialize>(json: bool, value: &T, text: impl Fn(&T) -> String) -> Result<(), Report> {
    if json {
        println!("{}", serde_json::to_string_pretty(value)?);
    } else {
        println!("{}", text(value));
    }

    Ok(())
}
