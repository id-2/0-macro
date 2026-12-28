//! Facts written inside macro calls: logs, included files, topics, and the
//! names in raw tokens.

use tree_sitter::Node;

use super::{Scope, Walk};
use crate::extract::source::children;
use crate::facts::{Call, Log, NameUse, Text};

const LOG_LEVELS: [&str; 5] = ["trace", "debug", "info", "warn", "error"];

impl Walk<'_> {
    pub(super) fn macro_call(&mut self, node: Node, scope: &Scope) {
        let name = node
            .child_by_field_name("macro")
            .map(|m| self.source.path(m))
            .unwrap_or_default();
        let short = name.rsplit("::").next().unwrap_or_default().to_string();
        let Some(tokens) = children(node).find(|c| c.kind() == "token_tree") else {
            return;
        };
        let line = self.source.line(node);

        let level = if LOG_LEVELS.contains(&short.as_str()) {
            Some(short.clone())
        } else if short.ends_with("_span") || short == "span" {
            Some("span".to_string())
        } else {
            None
        };
        if let Some(level) = level {
            let message = self.log_message(tokens);
            self.symbol(scope).logs.insert(Log {
                level,
                message,
                line,
            });
        }

        if short.starts_with("query_file") || short.starts_with("include_") {
            let file = children(tokens).find(|c| c.kind().ends_with("string_literal"));
            if let Some(file) = file {
                let value = self.source.string(file);
                self.symbol(scope).files.insert(Text { value, line });
            }
        }

        if short == "topics" {
            self.topic_entries(tokens, scope);
        }

        self.macro_tokens(tokens, scope);
    }

    /// The first literal that is not the value of a field.
    fn log_message(&self, tokens: Node) -> Option<String> {
        let tokens: Vec<Node> = children(tokens).collect();

        tokens
            .iter()
            .enumerate()
            .find(|(index, token)| {
                token.kind().ends_with("string_literal")
                    && index
                        .checked_sub(1)
                        .and_then(|i| tokens.get(i))
                        .is_none_or(|before| self.source.text(*before) != "=")
            })
            .map(|(_, token)| self.source.string(*token))
    }

    /// `Name => "topic"` pairs of the topic registry.
    fn topic_entries(&mut self, tokens: Node, scope: &Scope) {
        let tokens: Vec<Node> = children(tokens).collect();

        for window in tokens.windows(3) {
            let [name, arrow, topic] = window else {
                continue;
            };
            if name.kind() == "identifier" && self.source.text(*arrow) == "=>" {
                let name = self.source.text(*name).to_string();
                let topic = self.source.string(*topic);
                self.symbol(scope).entries.insert(name, topic);
            }
        }
    }

    /// Macro arguments are raw tokens: `name (` is read as a call.
    fn macro_tokens(&mut self, tree: Node, scope: &Scope) {
        let tokens: Vec<Node> = children(tree).collect();
        let mut path = String::new();
        let mut after_dot = false;

        for (index, token) in tokens.iter().enumerate() {
            let text = self.source.text(*token);
            let next = tokens.get(index + 1).map(|t| self.source.text(*t));

            match token.kind() {
                "identifier" | "self" | "super" | "crate" => {
                    path.push_str(text);
                    if next == Some("::") {
                        path.push_str("::");
                        continue;
                    }

                    let line = self.source.line(*token);
                    if next.is_some_and(|n| n.starts_with('(')) {
                        self.symbol(scope).calls.push(Call {
                            name: std::mem::take(&mut path),
                            receiver: after_dot.then(|| "?".to_string()),
                            line,
                            in_macro: true,
                        });
                    } else if path.contains("::") {
                        let name = std::mem::take(&mut path);
                        self.symbol(scope).uses.insert(NameUse {
                            name,
                            line,
                            builds: false,
                        });
                    } else if !after_dot {
                        let name = std::mem::take(&mut path);
                        self.identifiers[scope.symbol].insert((name, line));
                    }
                    path.clear();
                    after_dot = false;
                }
                "token_tree" => {
                    self.macro_tokens(*token, scope);
                    after_dot = false;
                }
                "string_literal" | "raw_string_literal" => {
                    self.string(*token, scope);
                    after_dot = false;
                }
                _ => {
                    if text != "::" {
                        path.clear();
                    }
                    after_dot = text == ".";
                }
            }
        }
    }
}
