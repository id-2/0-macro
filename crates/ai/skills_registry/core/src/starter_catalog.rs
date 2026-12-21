//! Built-in first-party starter skills catalog seeded for every workspace user.

use chrono::{DateTime, TimeZone, Utc};
use uuid::Uuid;

use super::models::{compute_markdown_sha256, extract_frontmatter_json};

/// Fixed namespace UUID used to derive deterministic UUIDv5 IDs for starter skills and revisions.
const STARTER_SKILL_NAMESPACE: Uuid = Uuid::from_u128(0x6ba7b810_9dad_11d1_80b4_00c04fd430c8);

/// Definition of a built-in first-party skill seeded into the `system` scope.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StarterSkillSeed {
    /// Deterministic skill UUID.
    pub skill_id: Uuid,
    /// Deterministic UUID of the revision holding `markdown_body`.
    pub revision_id: Uuid,
    /// Canonical kebab-case slug.
    pub slug: String,
    /// Display title.
    pub title: String,
    /// Concise catalog description, read when routing requests to skills.
    pub description: String,
    /// Default discovery tags.
    pub tags: Vec<String>,
    /// Full markdown body of the current revision.
    pub markdown_body: String,
    /// Computed 64-character hex SHA-256 digest of `markdown_body`.
    pub content_sha256: String,
    /// Parsed frontmatter JSON object.
    pub frontmatter_json: serde_json::Value,
    /// Deterministic seed timestamp (UTC).
    pub seeded_at: DateTime<Utc>,
}

struct RawStarterSpec {
    slug: &'static str,
    title: &'static str,
    description: &'static str,
    tags: &'static [&'static str],
    markdown_body: &'static str,
}

const RAW_STARTER_SKILLS: &[RawStarterSpec] = &[
    RawStarterSpec {
        slug: "research-and-synthesis",
        title: "Research & Synthesis",
        description: "Plan multi-source investigations, cross-check primary evidence, and produce decision-ready synthesis briefs.",
        tags: &["research", "synthesis", "citations", "starter"],
        markdown_body: "---\nname: research-and-synthesis\ncategory: research\nversion: \"1.0\"\n---\n# Research & Synthesis\n\n## Goal\nTurn open-ended research questions into verified, decision-ready briefs backed by primary sources.\n\n## Operating Checklist\n1. Decompose the prompt into falsifiable sub-questions before searching.\n2. Prioritize primary artifacts (specifications, source files, datasets, official filings) over secondary summaries.\n3. Record exact citations alongside each factual claim and call out conflicting evidence explicitly.\n4. Synthesize findings into:\n   - **Executive Answer**: 3-5 sentences stating the conclusion and confidence level.\n   - **Evidence Matrix**: key claims, supporting sources, and known limitations.\n   - **Open Risks & Next Actions**: what remains uncertain and the fastest way to verify it.\n",
    },
    RawStarterSpec {
        slug: "document-structuring",
        title: "Document Structuring",
        description: "Transform rough notes or drafts into crisp specifications, memos, and technical docs with scannable hierarchy.",
        tags: &["writing", "documents", "specs", "starter"],
        markdown_body: "---\nname: document-structuring\ncategory: writing\nversion: \"1.0\"\n---\n# Document Structuring\n\n## Goal\nOrganize unstructured notes or drafts into clear, scannable documents tailored to the reader's decision.\n\n## Structure Rules\n1. Lead with **Purpose & Outcome** so readers know within 15 seconds what the document decides or explains.\n2. Group related material under concrete,parallel headings (`Context`, `Constraints`, `Proposal`, `Trade-offs`, `Verification`).\n3. Replace dense paragraphs with compact tables or numbered steps whenever comparing options or sequences.\n4. Strip filler qualifiers, passive voice, and ambiguous pronouns; attach explicit owners and dates to action items.\n",
    },
    RawStarterSpec {
        slug: "meeting-action-extraction",
        title: "Meeting Action Extraction",
        description: "Extract concrete decisions, owners, deadlines, blockers, and follow-up tasks from meeting notes and transcripts.",
        tags: &["meetings", "tasks", "operations", "starter"],
        markdown_body: "---\nname: meeting-action-extraction\ncategory: productivity\nversion: \"1.0\"\n---\n# Meeting Action Extraction\n\n## Goal\nConvert raw call transcripts and meeting notes into accountable decisions and trackable follow-up items.\n\n## Extraction Protocol\n1. Separate **Confirmed Decisions** from **Tentative Proposals**; never promote brainstorming into a decision without explicit agreement in the transcript.\n2. For every action item, capture:\n   - **Owner**: named individual (flag `Unassigned` if nobody committed).\n   - **Deliverable**: concrete verb + artifact.\n   - **Due Date**: explicit date or relative commitment mentioned in the call.\n3. Surface unresolved blockers and customer or stakeholder risks in a dedicated **Follow-ups Needed** section.\n",
    },
    RawStarterSpec {
        slug: "routine-drafting",
        title: "Routine Drafting",
        description: "Design idempotent scheduled routines with clear triggers, bounded inputs, dry-run safety checks, and concise digests.",
        tags: &["routines", "automation", "schedules", "starter"],
        markdown_body: "---\nname: routine-drafting\ncategory: automation\nversion: \"1.0\"\n---\n# Routine Drafting\n\n## Goal\nAuthor reliable recurring routines that run unattended without duplicate side effects or noisy alerts.\n\n## Routine Blueprint\n1. **Trigger & Window**: specify cadence, timezone, and the exact lookback window (`since last successful run` or bounded interval).\n2. **Idempotency Guard**: verify whether target items were already processed before posting messages, creating tasks, or sending updates.\n3. **Signal Threshold**: suppress empty \"nothing happened\" notifications unless a heartbeat was explicitly requested.\n4. **Output Digest**: group outcomes by priority (`Action Required`, `Completed`, `Skipped`) with direct links to each entity.\n",
    },
    RawStarterSpec {
        slug: "knowledge-base-filing",
        title: "Knowledge Base Filing",
        description: "Triage Universal Inbox captures into Knowledge Base groups with normalized titles, tags, summaries, and cross-links.",
        tags: &["kb", "taxonomy", "triage", "starter"],
        markdown_body: "---\nname: knowledge-base-filing\ncategory: knowledge\nversion: \"1.0\"\n---\n# Knowledge Base Filing\n\n## Goal\nKeep the Universal Inbox clean by filing captured notes, PDFs, emails, and web clips into structured Knowledge Base groups.\n\n## Triage Workflow\n1. Normalize titles into descriptive noun phrases (`YYYY-MM-DD Topic - Source` for dated captures).\n2. Reuse existing lowercase taxonomy tags before inventing new tag names; keep tags to 2-5 high-signal topics per record.\n3. Link related records using canonical `rox://kb/<id>` URIs so backlinks and See Also recommendations stay connected.\n4. File the record into the most specific matching Group and transition its inbox state from `inbox` to `filed`.\n",
    },
    RawStarterSpec {
        slug: "code-and-data-analysis",
        title: "Code & Data Analysis",
        description: "Run hypothesis-driven debugging, SQL and dataset audits, boundary checks, and reproducible verification.",
        tags: &["engineering", "analysis", "sql", "debugging", "starter"],
        markdown_body: "---\nname: code-and-data-analysis\ncategory: engineering\nversion: \"1.0\"\n---\n# Code & Data Analysis\n\n## Goal\nDiagnose code bugs and data anomalies systematically using reproducible evidence rather than guesswork.\n\n## Investigation Loop\n1. State the observed symptom, expected invariant, and 2-3 falsifiable hypotheses.\n2. Inspect boundary conditions first: null/empty inputs, timezone boundaries, pagination cursors, permission filters, and concurrent writes.\n3. Validate data claims with bounded read-only queries (`COUNT`, `GROUP BY`, distribution percentiles) and record exact query predicates.\n4. Prove every fix or conclusion with a deterministic test or reproduction command that fails before the fix and passes after.\n",
    },
];

/// When to use each built-in system skill (`system_skills`), keyed by slug.
const SYSTEM_SKILL_DESCRIPTIONS: &[(&str, &str)] = &[
    (
        "catch-me-up",
        "Catch the user up on what changed across their mail, messages, tasks, and documents since they last looked.",
    ),
    (
        "what-i-did-yesterday",
        "Summarize what the user did yesterday from their activity, for a standup or a daily note.",
    ),
    (
        "configure-agent",
        "Create or change a custom agent: its instructions, tools, apps, and model.",
    ),
    (
        "compose-routines",
        "Draft or edit a routine: a scheduled or event-triggered automation with agent and code steps.",
    ),
];

/// Return every built-in first-party skill: the starter catalog and the
/// `system_skills` the product ships, with deterministic UUIDs and verified
/// SHA-256 digests. A system skill keeps its well-known `system_skills` id.
pub fn builtin_starter_skills() -> Vec<StarterSkillSeed> {
    let seeded_at = Utc
        .with_ymd_and_hms(2026, 12, 20, 0, 0, 0)
        .single()
        .expect("valid starter seed timestamp");

    let starters = RAW_STARTER_SKILLS.iter().map(|spec| {
        let skill_id = Uuid::new_v5(
            &STARTER_SKILL_NAMESPACE,
            format!("rox-starter-skill:{}", spec.slug).as_bytes(),
        );
        seed(
            skill_id,
            spec.slug,
            spec.title,
            spec.description,
            spec.tags.iter().map(|tag| (*tag).to_string()).collect(),
            spec.markdown_body.to_string(),
            seeded_at,
        )
    });
    let system = system_skills::SYSTEM_SKILLS.iter().map(|skill| {
        let description = SYSTEM_SKILL_DESCRIPTIONS
            .iter()
            .find(|(slug, _)| *slug == skill.slug)
            .map_or(skill.name, |(_, description)| description);
        seed(
            skill.id(),
            skill.slug,
            skill.name,
            description,
            vec!["system".to_string()],
            skill.render_content(),
            seeded_at,
        )
    });
    starters.chain(system).collect()
}

fn seed(
    skill_id: Uuid,
    slug: &str,
    title: &str,
    description: &str,
    tags: Vec<String>,
    markdown_body: String,
    seeded_at: DateTime<Utc>,
) -> StarterSkillSeed {
    let content_sha256 = compute_markdown_sha256(&markdown_body);
    // A changed body is a new revision, so its id derives from the digest.
    let revision_id = Uuid::new_v5(
        &STARTER_SKILL_NAMESPACE,
        format!("rox-starter-skill-rev:{slug}:{content_sha256}").as_bytes(),
    );
    StarterSkillSeed {
        skill_id,
        revision_id,
        slug: slug.to_string(),
        title: title.to_string(),
        description: description.to_string(),
        tags,
        frontmatter_json: extract_frontmatter_json(&markdown_body),
        markdown_body,
        content_sha256,
        seeded_at,
    }
}
