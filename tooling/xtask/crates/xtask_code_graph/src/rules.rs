//! The effect patterns and repository tables of `rules.toml`.

use std::collections::BTreeMap;

use rootcause::{Report, prelude::ResultExt};
use serde::Deserialize;
use strum::{AsRefStr, EnumIter, EnumString};

use crate::facts::{FileFacts, Symbol};

pub const SOURCE: &str = include_str!("rules.toml");

/// What a change may do beyond computing a value.
#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Hash,
    Deserialize,
    AsRefStr,
    EnumIter,
    EnumString,
)]
#[serde(rename_all = "snake_case")]
#[strum(serialize_all = "snake_case")]
pub enum EffectKind {
    SendsData,
    PaidLlm,
    Deletes,
    SchemaChange,
    PluginPermission,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rules {
    rule: Vec<Rule>,
    pub service_hosts: BTreeMap<String, String>,
    pub service_prefixes: BTreeMap<String, String>,
    pub migrations: Migrations,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Migrations {
    pub directories: Vec<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rule {
    pub effect: EffectKind,
    pub label: String,
    #[serde(default)]
    calls: Vec<String>,
    #[serde(default)]
    beside: Vec<String>,
    #[serde(default)]
    without: Vec<String>,
    #[serde(default)]
    urls: Vec<String>,
    #[serde(default)]
    paths: Vec<String>,
    #[serde(default)]
    except: Vec<String>,
    #[serde(default)]
    imports: Vec<String>,
}

impl EffectKind {
    pub fn title(self) -> &'static str {
        match self {
            Self::SendsData => "Sends data",
            Self::PaidLlm => "Paid model call",
            Self::Deletes => "Deletes data",
            Self::SchemaChange => "Changes the database schema",
            Self::PluginPermission => "Needs an extension permission",
        }
    }
}

impl Rules {
    pub fn load() -> Result<Self, Report> {
        let rules = toml::from_str(SOURCE).context("rules.toml does not parse")?;
        Ok(rules)
    }

    pub fn is_migration(&self, path: &str) -> bool {
        self.migrations.directories.iter().any(|dir| {
            path.strip_prefix(dir.as_str())
                .is_some_and(|rest| rest.starts_with('/'))
        })
    }

    /// Rules that match a symbol, with the line of the evidence.
    pub fn matches<'r>(
        &'r self,
        path: &'r str,
        facts: &'r FileFacts,
        symbol: &'r Symbol,
    ) -> impl Iterator<Item = (&'r Rule, u32)> {
        self.rule
            .iter()
            .filter(move |rule| !symbol.in_tests && rule.applies_to(path, facts))
            .filter_map(move |rule| Some((rule, rule.line(symbol)?)))
    }
}

impl Rule {
    fn applies_to(&self, path: &str, facts: &FileFacts) -> bool {
        let starts = |prefixes: &[String]| prefixes.iter().any(|p| path.starts_with(p.as_str()));

        (self.paths.is_empty() || starts(&self.paths))
            && !starts(&self.except)
            && (self.imports.is_empty() || self.imports.iter().any(|name| names(facts, name)))
    }

    fn line(&self, symbol: &Symbol) -> Option<u32> {
        let find = |wanted: &[String]| {
            symbol
                .calls
                .iter()
                .find(|c| {
                    let last = c.name.rsplit("::").next().unwrap_or(&c.name);
                    wanted.iter().any(|w| w == last)
                })
                .map(|c| c.line)
        };

        if find(&self.without).is_some()
            || (!self.beside.is_empty() && find(&self.beside).is_none())
        {
            return None;
        }

        let call = find(&self.calls);
        let url = symbol
            .url_texts
            .iter()
            .find(|text| {
                self.urls
                    .iter()
                    .any(|url| text.value.contains(url.as_str()))
            })
            .map(|text| text.line);
        match (self.calls.is_empty(), self.urls.is_empty()) {
            (false, true) => call,
            (true, false) => url,
            _ => call.and(url),
        }
    }
}

fn names(facts: &FileFacts, wanted: &str) -> bool {
    let is_from = |text: &str| {
        text.strip_prefix(wanted)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with("::") || rest.starts_with('/'))
    };

    facts.imports.iter().any(|i| is_from(&i.from))
        || facts.symbols.iter().any(|s| {
            s.calls.iter().any(|c| is_from(&c.name)) || s.uses.iter().any(|u| is_from(&u.name))
        })
}
