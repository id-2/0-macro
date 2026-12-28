//! Answers as text. `--json` gives the same answers in full.

use std::collections::BTreeMap;
use std::fmt::Write;

use crate::coverage::Coverage;
use crate::export::BuildManifest;
use crate::graph::NodeId;
use crate::impact::{EffectChange, Finding, Impact, Recall, TestAnswer, Unknown};
use crate::link::Linked;
use crate::overlap::OverlapReport;
use crate::permissions::Answer;
use crate::rules::EffectKind;
use crate::walk;

/// Longer lists end with a count.
const MAX_ITEMS: usize = 15;
const MAX_EDGES: usize = 60;

/// Markdown put together line by line.
#[derive(Default)]
struct Page {
    text: String,
}

impl Page {
    fn line(&mut self, line: impl AsRef<str>) {
        // Writing to a string cannot fail.
        let _ = writeln!(self.text, "{}", line.as_ref());
    }

    fn heading(&mut self, title: &str) {
        if !self.text.is_empty() {
            self.line("");
        }
        self.line(format!("## {title}"));
    }

    /// A heading and a list; nothing at all when the list is empty.
    fn section<S: AsRef<str>>(&mut self, title: &str, items: impl IntoIterator<Item = S>) {
        let items: Vec<S> = items.into_iter().collect();
        if items.is_empty() {
            return;
        }

        self.heading(&format!("{title} ({})", items.len()));
        self.items(&items);
    }

    fn items<S: AsRef<str>>(&mut self, items: &[S]) {
        for item in items.iter().take(MAX_ITEMS) {
            self.line(format!("- {}", item.as_ref()));
        }
        if items.len() > MAX_ITEMS {
            self.line(format!("- and {} more", items.len() - MAX_ITEMS));
        }
    }

    fn findings(&mut self, title: &str, found: &[Finding]) {
        if found.is_empty() {
            return;
        }

        self.heading(&format!("{title} ({})", found.len()));
        for finding in found.iter().take(MAX_ITEMS) {
            self.line(format!(
                "- {} ({}, {} steps)",
                finding.id,
                finding.confidence.as_ref(),
                finding.steps
            ));
            for step in &finding.why {
                self.line(format!("  - {step}"));
            }
        }
        if found.len() > MAX_ITEMS {
            self.line(format!("- and {} more", found.len() - MAX_ITEMS));
        }
    }
}

fn effect_title(kind: &str) -> &str {
    match kind.parse::<EffectKind>() {
        Ok(known) => known.title(),
        Err(_) => kind,
    }
}

pub fn impact(impact: &Impact) -> String {
    let mut page = Page::default();
    page.line(format!("# Impact of {}..{}", impact.base, impact.head));

    let effect = |e: &EffectChange| {
        format!(
            "{}: {} in {} ({})",
            effect_title(&e.effect),
            e.what,
            e.symbol,
            e.evidence
        )
    };
    page.section("New effects", impact.new_effects.iter().map(effect));
    page.section("Removed effects", impact.removed_effects.iter().map(effect));
    for (kind, found) in &impact.reachable_effects {
        page.findings(
            &format!("{}, through code the change uses", effect_title(kind)),
            found,
        );
    }
    for (kind, found) in &impact.surfaces {
        page.findings(&format!("Depends on the change: {kind}"), found);
    }
    page.section("New logs", &impact.new_logs);
    page.section("Removed logs", &impact.removed_logs);
    page.section(
        "Changed items",
        impact
            .changed
            .iter()
            .map(|c| format!("{} at {}", c.id, c.place)),
    );

    page.line("");
    page.line(tests(&TestAnswer {
        tests: &impact.tests,
        unknown: &impact.unknown,
    }));

    page.text
}

fn unknown(page: &mut Page, unknown: &Unknown) {
    page.section(
        "Unknown: files no reader understands",
        &unknown.unmodelled_files,
    );
    page.section("Unknown: changes outside named items", &unknown.loose_files);
    page.section("Unknown: names, SQL and routes not resolved", &unknown.gaps);
    page.section(
        "Unknown: methods with an everyday name, whose callers are found by type only",
        &unknown.common_names,
    );
    page.section("Changed items nothing refers to", &unknown.unreferenced);
}

pub fn tests(answer: &TestAnswer) -> String {
    let selection = answer.tests;
    let mut page = Page::default();
    page.line("## Tests to run");
    page.line("These come first. They do not replace the checks CI runs.");

    if selection.run.is_empty() && selection.whole.is_empty() {
        page.line("");
        page.line("The graph links no test to this change.");
    }
    for package in &selection.run {
        page.line("");
        page.line(format!(
            "{} ({} tests)",
            package.package,
            package.tests.len()
        ));
        page.line(format!("    {}", package.command));
        for test in package.tests.iter().take(3) {
            page.line(format!(
                "- {} ({}, {} steps)",
                test.id,
                test.confidence.as_ref(),
                test.steps
            ));
            for step in &test.why {
                page.line(format!("  - {step}"));
            }
        }
        if package.tests.len() > 3 {
            page.line(format!("- and {} more", package.tests.len() - 3));
        }
    }

    page.section(
        "Run whole: the graph cannot pick tests here",
        selection.whole.iter().map(|w| {
            let reasons: Vec<&str> = w.reasons.iter().map(String::as_str).collect();
            format!("{}: `{}` ({})", w.package, w.command, reasons.join("; "))
        }),
    );
    page.section(
        "No package's tests cover these: choose by hand",
        &selection.uncovered,
    );
    page.section(
        "May be affected, through a name with several targets",
        selection
            .maybe
            .iter()
            .map(|m| format!("{}: {} tests", m.package, m.tests)),
    );

    page.section(
        "Talk to the change over HTTP: run if a request or an answer changed",
        selection
            .remote
            .iter()
            .map(|m| format!("{}: {} tests", m.package, m.tests)),
    );
    unknown(&mut page, answer.unknown);

    page.text
}

pub fn recall(recall: &Recall) -> String {
    let mut page = Page::default();
    page.line(format!(
        "{} of {} edited tests are reached from the changed code ({}..{})",
        recall.found.len(),
        recall.found.len() + recall.missed.len(),
        recall.base,
        recall.head
    ));
    page.findings("Reached", &recall.found);
    page.section("Not reached", &recall.missed);
    page.text
}

pub fn overlap(report: &OverlapReport) -> String {
    let mut page = Page::default();
    page.line(format!("# Overlap on {}", report.base));
    page.section(
        "Branches",
        report.branches.iter().map(|b| {
            format!(
                "{} at {}: {} files, {} named items",
                b.name, b.commit, b.files, b.symbols
            )
        }),
    );

    page.section(
        "Conflicts with the base already",
        report
            .branches
            .iter()
            .flat_map(|b| b.base_conflicts.iter().map(|f| format!("{}: {f}", b.name))),
    );

    if report.overlaps.is_empty() {
        page.line("");
        page.line("No overlap was found.");
    }
    for overlap in &report.overlaps {
        page.heading(&format!("{} and {}", overlap.left, overlap.right));
        let parts = [
            ("git cannot merge by itself", &overlap.conflicts),
            ("both change", &overlap.same_symbols),
            ("both touch the file", &overlap.same_files),
            ("one uses what the other changes", &overlap.dependencies),
            (
                "one may use what the other changes, by name only",
                &overlap.possible_dependencies,
            ),
            ("both write the table", &overlap.same_tables),
            ("one alters the table the other reads", &overlap.read_tables),
            ("migration order", &overlap.migrations),
            ("both ask for the permission", &overlap.same_permissions),
        ];
        for (title, items) in parts.into_iter().filter(|(_, items)| !items.is_empty()) {
            page.line("");
            page.line(format!("{title} ({}):", items.len()));
            page.items(items);
        }
    }

    page.section("Migrations older than the base", &report.late_migrations);
    page.section("Unknown", &report.unknown);
    page.text
}

pub fn permissions(answer: &Answer) -> String {
    let mut page = Page::default();
    if answer.extensions.is_empty() {
        page.line("No extension that was read asks for more or less than before.");
    }
    page.section(
        "Unknown: manifests that do not parse, so what they ask for is not known",
        &answer.unread,
    );

    for report in &answer.extensions {
        let state = match (report.is_new, report.is_removed) {
            (true, _) => " (new)",
            (_, true) => " (removed)",
            _ => "",
        };
        page.heading(&format!("{}{state}", report.extension));
        for permission in &report.added {
            let optional = if permission.optional {
                ", optional"
            } else {
                ""
            };
            page.line("");
            page.line(format!("### {}{optional}", permission.capability));
            if let Some(opens) = &permission.opens {
                page.line(format!("- Opens: {opens}"));
            }
            if let Some(reason) = &permission.reason {
                page.line(format!("- The author's reason: {reason}"));
            }
            if !permission.scope.is_null() {
                page.line(format!("- Scope: {}", permission.scope));
            }
            if !permission.host_methods.is_empty() {
                page.line(format!(
                    "- Host calls: {}",
                    Vec::from_iter(permission.host_methods.iter().map(String::as_str)).join(", ")
                ));
            }
            for used in &permission.used_by {
                let title = used.title.as_deref().unwrap_or("no title");
                let hint = used
                    .hint
                    .as_ref()
                    .map_or_else(String::new, |hint| format!(", {hint}"));
                page.line(format!("- Needed by {}: {title}{hint}", used.contribution));
                for code in &used.code {
                    page.line(format!("  - runs {code}"));
                }
                if !used.effects.is_empty() {
                    page.line(format!("  - reaches {}", used.effects.join(", ")));
                }
            }
            for warning in &permission.warnings {
                page.line(format!("- Check: {warning}"));
            }
        }
        page.section("No longer asked for", &report.removed);
    }

    page.text
}

pub fn coverage(coverage: &Coverage) -> String {
    let counts = |map: &BTreeMap<String, usize>| -> Vec<String> {
        map.iter().map(|(k, v)| format!("{k}: {v}")).collect()
    };
    let mut page = Page::default();
    page.line(format!("# Coverage at {}", coverage.commit));
    page.line(format!(
        "{} code files read, {} of them with a region the parser could not read.",
        coverage.code_files, coverage.partly_read
    ));

    page.section("Left out on purpose", counts(&coverage.skipped));
    page.section("Not read", &coverage.unreadable);
    page.heading("Nodes");
    for line in counts(&coverage.nodes) {
        page.line(format!("- {line}"));
    }
    page.section("Edges by origin and confidence", counts(&coverage.edges));
    page.section(
        "Names",
        coverage.names.iter().map(|(language, n)| {
            format!(
                "{language}: {} resolved, {} inferred, {} ambiguous, {} unresolved, {} outside the repository",
                n.resolved, n.inferred, n.ambiguous, n.unresolved, n.external
            )
        }),
    );
    page.section(
        "Routes",
        [
            format!("with code behind them: {}", coverage.routes_with_code),
            format!("without: {}", coverage.routes_without_code),
        ],
    );
    page.section("Known gaps", counts(&coverage.gaps));
    page.section("Not modelled", &coverage.not_modelled);

    page.text
}

pub fn manifest(manifest: &BuildManifest) -> String {
    format!(
        "{} nodes, {} edges, {} gaps at {}\nsha256 {}",
        manifest.nodes, manifest.edges, manifest.gaps, manifest.commit, manifest.graph_sha256
    )
}

/// A node with its edges and gaps, or the ids that hold the text.
pub fn explain(linked: &Linked, id: &str) -> Vec<String> {
    let graph = &linked.graph;
    let Some(found) = graph.find(id) else {
        let mut ids: Vec<&str> = graph
            .nodes
            .iter()
            .map(|n| n.id.as_str())
            .filter(|known| known.contains(id))
            .collect();
        ids.sort_unstable();
        let mut lines = vec![format!("No node has the id {id}; {} hold it:", ids.len())];
        lines.extend(ids.iter().take(MAX_EDGES).map(|known| format!("- {known}")));
        return lines;
    };

    let mut lines = Vec::new();
    if let Some(node) = graph.nodes.get(found) {
        lines.push(format!(
            "{} {} at {}",
            node.kind.as_ref(),
            node.id,
            node.place()
        ));
    }
    lines.extend(edges(linked, found));
    lines.extend(
        linked
            .gaps
            .iter()
            .filter(|gap| gap.node == found)
            .map(|gap| {
                format!(
                    "unknown: {} {} (line {})",
                    gap.kind.as_ref(),
                    gap.text,
                    gap.line
                )
            }),
    );

    lines
}

fn edges(linked: &Linked, node: NodeId) -> Vec<String> {
    let graph = &linked.graph;
    let sides = [
        (
            "Depends on",
            graph
                .outgoing(node)
                .map(|e| walk::describe(graph, e))
                .collect::<Vec<_>>(),
        ),
        (
            "Used by",
            graph
                .incoming(node)
                .map(|e| walk::describe(graph, e))
                .collect(),
        ),
    ];

    sides
        .into_iter()
        .flat_map(|(title, edges)| {
            let more = edges.len().saturating_sub(MAX_EDGES);
            let tail = (more > 0).then(|| format!("- and {more} more"));
            std::iter::once(format!("{title} ({}):", edges.len()))
                .chain(edges.into_iter().take(MAX_EDGES).map(|e| format!("- {e}")))
                .chain(tail)
        })
        .collect()
}
