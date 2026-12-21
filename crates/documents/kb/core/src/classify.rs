//! Pure domain Classify auto-filing scorer and Smart Rule filter matcher.

use std::collections::{HashMap, HashSet};
use uuid::Uuid;

use super::models::{
    InboxState, KbClassifyGroupSuggestion, KbClassifyResponse, KbClassifyTagSuggestion, KbTag,
};

/// Snapshot of a candidate Group inside a KB database for Classify scoring.
#[derive(Debug, Clone)]
pub struct ClassifyCandidateGroup {
    /// Group `"Project"."id"`.
    pub group_id: String,
    /// Group display name.
    pub group_name: String,
}

/// Snapshot of an existing record in the KB database used as Classify training signal.
#[derive(Debug, Clone)]
pub struct ClassifyPeerRecord {
    /// Document ID.
    pub id: String,
    /// Record title / filename.
    pub name: String,
    /// Leading extracted text.
    pub extracted_text: String,
    /// All Group IDs (primary + replicants) containing this record.
    pub group_ids: Vec<String>,
    /// Applied tags on this record.
    pub tags: Vec<KbTag>,
    /// Optional 1536-dim embedding vector.
    pub embedding: Option<Vec<f32>>,
}

/// Input corpus for computing DEVONthink-style Classify group and tag recommendations.
#[derive(Debug, Clone)]
pub struct ClassifyInput {
    /// Target record ID being classified.
    pub record_id: String,
    /// Target record title / filename.
    pub name: String,
    /// Target record extracted plain text.
    pub extracted_text: String,
    /// Target record's current primary Group ID (if filed).
    pub current_primary_group_id: Option<String>,
    /// Target record's current Replicant Group IDs.
    pub current_replicant_group_ids: Vec<String>,
    /// Target record's current tags.
    pub current_tags: Vec<KbTag>,
    /// Target record's 1536-dim embedding vector, if present.
    pub embedding: Option<Vec<f32>>,
    /// All non-inbox Groups in the database.
    pub candidate_groups: Vec<ClassifyCandidateGroup>,
    /// Other accessible records in the database.
    pub peer_records: Vec<ClassifyPeerRecord>,
    /// Known accessible Tag options across the caller's Tag Sets.
    pub known_tags: Vec<KbTag>,
}

const STOP_WORDS: &[&str] = &[
    "the", "and", "for", "with", "that", "this", "from", "into", "are", "was", "were", "have",
    "has", "had", "not", "but", "you", "your", "all", "can", "will", "just", "than", "then",
    "also", "its", "our", "out", "use", "used", "using", "http", "https", "www", "com", "org",
];

/// Tokenize text into normalized lowercase alphanumeric stems (>= 2 chars, excluding stop words).
pub fn tokenize_lexical_terms(text: &str) -> HashSet<String> {
    text.split(|c: char| !c.is_alphanumeric())
        .map(|tok| tok.trim().to_lowercase())
        .filter(|tok| tok.chars().count() >= 2 && !STOP_WORDS.contains(&tok.as_str()))
        .collect()
}

/// Compute cosine similarity in `0.0..=1.0` between two equal-length vectors.
pub fn cosine_similarity(a: &[f32], b: &[f32]) -> f64 {
    if a.is_empty() || a.len() != b.len() {
        return 0.0;
    }
    let mut dot = 0.0_f64;
    let mut norm_a = 0.0_f64;
    let mut norm_b = 0.0_f64;
    for (va, vb) in a.iter().zip(b.iter()) {
        let fa = f64::from(*va);
        let fb = f64::from(*vb);
        if !fa.is_finite() || !fb.is_finite() {
            return 0.0;
        }
        dot += fa * fb;
        norm_a += fa * fa;
        norm_b += fb * fb;
    }
    let denom = norm_a.sqrt() * norm_b.sqrt();
    if denom <= f64::EPSILON {
        0.0
    } else {
        (dot / denom).clamp(0.0, 1.0)
    }
}

fn jaccard_overlap(a: &HashSet<String>, b: &HashSet<String>) -> f64 {
    if a.is_empty() || b.is_empty() {
        return 0.0;
    }
    let inter = a.intersection(b).count() as f64;
    if inter == 0.0 {
        return 0.0;
    }
    let union = a.union(b).count() as f64;
    (inter / union).clamp(0.0, 1.0)
}

fn containment_overlap(needle: &HashSet<String>, haystack: &HashSet<String>) -> f64 {
    if needle.is_empty() || haystack.is_empty() {
        return 0.0;
    }
    let hits = needle.intersection(haystack).count() as f64;
    (hits / (needle.len() as f64)).clamp(0.0, 1.0)
}

fn round_score(value: f64) -> f64 {
    ((value.clamp(0.0, 1.0)) * 10_000.0).round() / 10_000.0
}

/// Score and rank candidate destination Groups and Tags for a KB record.
pub fn rank_classify_candidates(input: &ClassifyInput) -> KbClassifyResponse {
    let target_title_terms = tokenize_lexical_terms(&input.name);
    let mut target_all_terms = tokenize_lexical_terms(&input.extracted_text);
    for t in &target_title_terms {
        target_all_terms.insert(t.clone());
    }
    let target_tag_names: HashSet<String> = input
        .current_tags
        .iter()
        .map(|t| t.name.trim().to_lowercase())
        .filter(|s| !s.is_empty())
        .collect();
    for tag in &target_tag_names {
        for tok in tokenize_lexical_terms(tag) {
            target_all_terms.insert(tok);
        }
    }

    let already_in_groups: HashSet<&str> = input
        .current_primary_group_id
        .as_deref()
        .into_iter()
        .chain(input.current_replicant_group_ids.iter().map(String::as_str))
        .collect();

    // Score each peer record once so both Group and Tag recommendations share peer similarities.
    struct ScoredPeer<'a> {
        peer: &'a ClassifyPeerRecord,
        lexical_sim: f64,
        vector_sim: Option<f64>,
        tag_sim: f64,
        combined_sim: f64,
    }

    let mut scored_peers: Vec<ScoredPeer<'_>> = Vec::with_capacity(input.peer_records.len());
    for peer in &input.peer_records {
        if peer.id == input.record_id {
            continue;
        }
        let mut peer_terms = tokenize_lexical_terms(&peer.extracted_text);
        let peer_title_terms = tokenize_lexical_terms(&peer.name);
        for t in &peer_title_terms {
            peer_terms.insert(t.clone());
        }
        let peer_tags: HashSet<String> = peer
            .tags
            .iter()
            .map(|t| t.name.trim().to_lowercase())
            .filter(|s| !s.is_empty())
            .collect();

        let body_jaccard = jaccard_overlap(&target_all_terms, &peer_terms);
        let title_jaccard = jaccard_overlap(&target_title_terms, &peer_title_terms);
        let lexical_sim = (0.65 * body_jaccard + 0.35 * title_jaccard).max(body_jaccard);
        let tag_sim = jaccard_overlap(&target_tag_names, &peer_tags);
        let vector_sim = match (&input.embedding, &peer.embedding) {
            (Some(a), Some(b)) => Some(cosine_similarity(a, b)),
            _ => None,
        };

        let combined_sim = match vector_sim {
            Some(v_sim) => {
                if target_tag_names.is_empty() {
                    0.45 * lexical_sim + 0.55 * v_sim
                } else {
                    0.35 * lexical_sim + 0.45 * v_sim + 0.20 * tag_sim
                }
            }
            None => {
                if target_tag_names.is_empty() {
                    lexical_sim
                } else {
                    (0.70 * lexical_sim + 0.30 * tag_sim).max(0.85 * tag_sim)
                }
            }
        };

        scored_peers.push(ScoredPeer {
            peer,
            lexical_sim,
            vector_sim,
            tag_sim,
            combined_sim: combined_sim.clamp(0.0, 1.0),
        });
    }

    // 1. Rank candidate Groups.
    let mut group_suggestions: Vec<KbClassifyGroupSuggestion> = Vec::new();
    for group in &input.candidate_groups {
        if already_in_groups.contains(group.group_id.as_str()) {
            continue;
        }
        let group_name_terms = tokenize_lexical_terms(&group.group_name);
        let name_title_hit = containment_overlap(&group_name_terms, &target_title_terms);
        let name_body_hit = containment_overlap(&group_name_terms, &target_all_terms);
        let name_affinity =
            (0.70 * name_title_hit + 0.30 * name_body_hit).max(0.80 * name_body_hit);

        let mut peer_scores: Vec<f64> = Vec::new();
        let mut max_vec = 0.0_f64;
        let mut max_lex = 0.0_f64;
        let mut max_tag = 0.0_f64;
        for sp in &scored_peers {
            if sp.peer.group_ids.iter().any(|gid| gid == &group.group_id) {
                peer_scores.push(sp.combined_sim);
                if let Some(vs) = sp.vector_sim {
                    max_vec = max_vec.max(vs);
                }
                max_lex = max_lex.max(sp.lexical_sim);
                max_tag = max_tag.max(sp.tag_sim);
            }
        }
        peer_scores.sort_by(|a, b| b.total_cmp(a));
        let top_peers_avg = if peer_scores.is_empty() {
            0.0
        } else {
            let take_n = peer_scores.len().min(3);
            peer_scores[..take_n].iter().sum::<f64>() / (take_n as f64)
        };
        let top_peer_max = peer_scores.first().copied().unwrap_or(0.0);
        let peer_affinity = 0.60 * top_peer_max + 0.40 * top_peers_avg;

        let raw_score = if peer_scores.is_empty() {
            0.85 * name_affinity
        } else {
            (0.75 * peer_affinity + 0.25 * name_affinity)
                .max(peer_affinity)
                .max(0.80 * name_affinity)
        };
        let score = round_score(raw_score);
        if score <= 0.02 {
            continue;
        }

        let mut reasons = Vec::new();
        if max_vec >= 0.25 {
            reasons.push("vector_similarity".to_string());
        }
        if max_lex >= 0.10 {
            reasons.push("lexical_overlap".to_string());
        }
        if max_tag >= 0.15 {
            reasons.push("tag_overlap".to_string());
        }
        if name_affinity >= 0.25 {
            reasons.push("group_name_match".to_string());
        }
        if reasons.is_empty() {
            reasons.push("content_similarity".to_string());
        }

        group_suggestions.push(KbClassifyGroupSuggestion {
            group_id: group.group_id.clone(),
            group_name: group.group_name.clone(),
            score,
            reasons,
        });
    }

    group_suggestions.sort_by(|a, b| {
        b.score
            .total_cmp(&a.score)
            .then_with(|| a.group_name.cmp(&b.group_name))
    });
    group_suggestions.truncate(5);

    // 2. Rank candidate Tags (excluding tags already applied to the record).
    #[derive(Default)]
    struct TagAcc {
        option_id: Option<Uuid>,
        display_name: String,
        color: Option<String>,
        peer_sims: Vec<f64>,
    }

    let mut tag_map: HashMap<String, TagAcc> = HashMap::new();
    for known in &input.known_tags {
        let lower = known.name.trim().to_lowercase();
        if lower.is_empty() || target_tag_names.contains(&lower) {
            continue;
        }
        tag_map.entry(lower).or_insert_with(|| TagAcc {
            option_id: Some(known.option_id),
            display_name: known.name.trim().to_string(),
            color: known.color.clone(),
            peer_sims: Vec::new(),
        });
    }

    for sp in &scored_peers {
        for tag in &sp.peer.tags {
            let lower = tag.name.trim().to_lowercase();
            if lower.is_empty() || target_tag_names.contains(&lower) {
                continue;
            }
            let entry = tag_map.entry(lower).or_insert_with(|| TagAcc {
                option_id: Some(tag.option_id),
                display_name: tag.name.trim().to_string(),
                color: tag.color.clone(),
                peer_sims: Vec::new(),
            });
            if sp.combined_sim > 0.0 {
                entry.peer_sims.push(sp.combined_sim);
            }
        }
    }

    let lower_title = input.name.to_lowercase();
    let lower_text = input.extracted_text.to_lowercase();
    let mut tag_suggestions: Vec<KbClassifyTagSuggestion> = Vec::new();
    for (lower_tag, mut acc) in tag_map {
        acc.peer_sims.sort_by(|a, b| b.total_cmp(a));
        let top_peer = acc.peer_sims.first().copied().unwrap_or(0.0);
        let avg_top = if acc.peer_sims.is_empty() {
            0.0
        } else {
            let n = acc.peer_sims.len().min(3);
            acc.peer_sims[..n].iter().sum::<f64>() / (n as f64)
        };
        let peer_signal = 0.65 * top_peer + 0.35 * avg_top;

        let tag_terms = tokenize_lexical_terms(&lower_tag);
        let term_hit = containment_overlap(&tag_terms, &target_all_terms);
        let direct_mention = if lower_title.contains(&lower_tag) {
            0.85
        } else if lower_text.contains(&lower_tag) {
            0.65
        } else {
            0.55 * term_hit
        };

        let raw_score = (0.70 * peer_signal + 0.30 * direct_mention)
            .max(peer_signal)
            .max(direct_mention);
        let score = round_score(raw_score);
        if score <= 0.05 {
            continue;
        }
        tag_suggestions.push(KbClassifyTagSuggestion {
            option_id: acc.option_id,
            name: acc.display_name,
            color: acc.color,
            score,
        });
    }

    tag_suggestions.sort_by(|a, b| {
        b.score
            .total_cmp(&a.score)
            .then_with(|| a.name.cmp(&b.name))
    });
    tag_suggestions.truncate(8);

    KbClassifyResponse {
        record_id: input.record_id.clone(),
        suggested_groups: group_suggestions,
        suggested_tags: tag_suggestions,
    }
}

/// Candidate record attributes evaluated against a Smart Rule's `filter_query`.
#[derive(Debug, Clone)]
pub struct SmartRuleEvalCandidate<'a> {
    /// Record title / filename.
    pub name: &'a str,
    /// Normalized file type extension (`pdf`, `md`, etc.).
    pub file_type: &'a str,
    /// Current inbox triage state.
    pub inbox_state: InboxState,
    /// Extracted plain text.
    pub extracted_text: &'a str,
    /// Optional origin URL.
    pub source_url: Option<&'a str>,
    /// Applied tag names.
    pub tag_names: &'a [String],
}

fn tokenize_rule_filter(raw: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut current = String::new();
    let mut in_quotes = false;
    for ch in raw.chars() {
        if ch == '"' {
            in_quotes = !in_quotes;
            current.push(ch);
        } else if ch.is_whitespace() && !in_quotes {
            if !current.is_empty() {
                tokens.push(std::mem::take(&mut current));
            }
        } else {
            current.push(ch);
        }
    }
    if !current.is_empty() {
        tokens.push(current);
    }
    tokens
}

fn unquote(raw: &str) -> &str {
    let trimmed = raw.trim();
    if let Some(inner) = trimmed.strip_prefix('"').and_then(|s| s.strip_suffix('"')) {
        return inner.trim();
    }
    if let Some(inner) = trimmed
        .strip_prefix('\'')
        .and_then(|s| s.strip_suffix('\''))
    {
        return inner.trim();
    }
    trimmed
}

/// Evaluate whether `candidate` matches a Smart Rule `filter_query`.
///
/// Supports:
/// - Empty query (matches every record in the rule's database)
/// - `tag:<name>` or `tag:"multi word"` (case-insensitive tag match)
/// - `type:<ext>` or `ext:<ext>` (case-insensitive normalized file type match)
/// - `state:<inbox|filed|archived>` (inbox triage state match)
/// - Free-text terms and `"quoted phrases"` (case-insensitive substring match across title, text, and source URL)
pub fn record_matches_smart_rule_filter(
    filter_query: &str,
    candidate: &SmartRuleEvalCandidate<'_>,
) -> bool {
    let trimmed = filter_query.trim();
    if trimmed.is_empty() {
        return true;
    }

    let lower_tags: Vec<String> = candidate
        .tag_names
        .iter()
        .map(|t| t.trim().to_lowercase())
        .collect();
    let lower_ft = candidate
        .file_type
        .trim()
        .trim_start_matches('.')
        .to_ascii_lowercase();
    let haystack = format!(
        "{}\n{}\n{}",
        candidate.name.to_lowercase(),
        candidate.extracted_text.to_lowercase(),
        candidate.source_url.unwrap_or("").to_lowercase()
    );

    for token in tokenize_rule_filter(trimmed) {
        let lower_tok = token.to_lowercase();
        if let Some(rest) = lower_tok.strip_prefix("tag:") {
            let wanted = unquote(rest);
            if !wanted.is_empty() && !lower_tags.iter().any(|t| t == wanted) {
                return false;
            }
            continue;
        }
        if let Some(rest) = lower_tok
            .strip_prefix("type:")
            .or_else(|| lower_tok.strip_prefix("ext:"))
        {
            let wanted = unquote(rest).trim_start_matches('.');
            if !wanted.is_empty() && lower_ft != wanted {
                return false;
            }
            continue;
        }
        if let Some(rest) = lower_tok.strip_prefix("state:") {
            let wanted = unquote(rest);
            if !wanted.is_empty() && candidate.inbox_state.as_str() != wanted {
                return false;
            }
            continue;
        }
        let phrase = unquote(&lower_tok);
        if !phrase.is_empty() && !haystack.contains(phrase) {
            return false;
        }
    }

    true
}
