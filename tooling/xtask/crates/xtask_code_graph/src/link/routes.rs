//! Matches HTTP calls and handlers to the operations of the specifications.

use std::collections::{BTreeMap, HashMap};

use crate::data::Operation;
use crate::facts::Request;
use crate::graph::{Confidence, NodeId};
use crate::rules::Rules;

type ServiceAndVerb = (String, String);
type Segments = Vec<String>;

pub struct Routes<'r> {
    rules: &'r Rules,
    by_service: BTreeMap<ServiceAndVerb, Vec<(Segments, NodeId)>>,
    by_operation: HashMap<(String, String), NodeId>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Match {
    One(NodeId),
    /// The call has a known host, but no route fits what is written.
    Unknown,
    /// Not a call to this repository's services.
    NotOurs,
}

impl<'r> Routes<'r> {
    pub fn new(rules: &'r Rules) -> Self {
        Self {
            rules,
            by_service: BTreeMap::new(),
            by_operation: HashMap::new(),
        }
    }

    pub fn add(&mut self, operation: &Operation, node: NodeId) {
        let key = (operation.service.clone(), operation.verb.clone());
        self.by_service
            .entry(key)
            .or_default()
            .push((segments(&operation.path), node));
        self.by_operation
            .insert((plain(&operation.service), plain(&operation.id)), node);
    }

    /// `this.client.<service>.<operation>` of the SDK.
    ///
    /// A closure may name the client as it likes: `(c) => c.storage.deleteBot()`.
    /// Then only the service and the operation say that this is a request.
    pub fn operation(&self, receiver: &str, name: &str) -> Option<(NodeId, Confidence)> {
        let (client, service) = receiver.rsplit_once('.')?;
        let confidence = if client.ends_with("client") {
            Confidence::Resolved
        } else if client.contains(['.', '?']) {
            return None;
        } else {
            Confidence::Inferred
        };

        let route = self.by_operation.get(&(plain(service), plain(name)))?;
        Some((*route, confidence))
    }

    pub fn request(&self, request: &Request) -> Match {
        let Some(host) = &request.host else {
            return self.without_host(request);
        };
        let Some(service) = self.rules.service_hosts.get(host) else {
            return Match::Unknown;
        };

        let verbs: Vec<&str> = match &request.verb {
            Some(verb) => vec![verb],
            // Options were passed without a readable method.
            None => vec!["GET", "POST", "PUT", "PATCH", "DELETE"],
        };
        let mut found: Vec<NodeId> = verbs
            .iter()
            .filter_map(|verb| self.best(service, verb, &request.path))
            .collect();
        found.dedup();

        match found.as_slice() {
            [only] => Match::One(*only),
            _ => Match::Unknown,
        }
    }

    fn without_host(&self, request: &Request) -> Match {
        let verb = request.verb.as_deref().unwrap_or("GET");
        let services = self.by_service.keys().filter(|(_, v)| v == verb);
        let found: Vec<NodeId> = services
            .filter_map(|(service, _)| self.best(service, verb, &request.path))
            .collect();

        match found.as_slice() {
            [only] => Match::One(*only),
            _ => Match::NotOurs,
        }
    }

    /// The route that fits with the most literal segments.
    fn best(&self, service: &str, verb: &str, path: &str) -> Option<NodeId> {
        let routes = self
            .by_service
            .get(&(service.to_string(), verb.to_string()))?;
        let prefix = self.rules.service_prefixes.get(service);
        let written = path_without_query_variable(path);
        let forms = [
            Some(written.clone()),
            prefix.map(|prefix| format!("{prefix}{written}")),
            prefix.and_then(|prefix| written.strip_prefix(prefix.as_str()).map(str::to_string)),
        ];

        forms.into_iter().flatten().find_map(|form| {
            let wanted = segments(&form);
            routes
                .iter()
                .filter_map(|(route, node)| Some((literal_matches(route, &wanted)?, *node)))
                .max_by_key(|(score, node)| (*score, std::cmp::Reverse(*node)))
                .map(|(_, node)| node)
        })
    }
}

/// Splits a path and replaces every parameter with `{}`.
pub fn segments(path: &str) -> Vec<String> {
    path.split('/')
        .filter(|part| !part.is_empty())
        .map(|part| match (part.find('{'), part.rfind('}')) {
            (Some(open), Some(close)) if open < close => {
                let before = part.get(..open).unwrap_or_default();
                let after = part.get(close + 1..).unwrap_or_default();
                format!("{before}{{}}{after}")
            }
            _ => part.to_string(),
        })
        .collect()
}

/// `/items${query}` reads as `/items{}`; the variable holds the query string.
fn path_without_query_variable(path: &str) -> String {
    match path.strip_suffix("{}") {
        Some(before) if !before.ends_with('/') && !before.is_empty() => before.to_string(),
        _ => path.to_string(),
    }
}

/// How many segments are the same text, if every segment fits.
fn literal_matches(route: &[String], wanted: &[String]) -> Option<usize> {
    if route.len() != wanted.len() {
        return None;
    }

    let mut literal = 0;
    for (known, asked) in route.iter().zip(wanted) {
        if known == asked {
            literal += usize::from(known != "{}");
        } else if known != "{}" {
            return None;
        }
    }

    Some(literal)
}

/// Letters and digits only: `agentHarness` and `agent-harness` are one name.
fn plain(name: &str) -> String {
    name.chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|c| c.to_ascii_lowercase())
        .collect()
}
