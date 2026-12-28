//! Finds the tables a SQL text touches and how.
//!
//! This is a token scan, not a SQL parser: it looks at the word before each
//! table name. Common table expressions are left out, and text it cannot place
//! yields nothing.

use std::collections::BTreeSet;

use crate::facts::{TableAction, TableUse};

#[cfg(test)]
mod test;

#[derive(Debug, Clone, PartialEq)]
struct Token {
    text: String,
    quoted: bool,
    line: u32,
}

/// Stands in a text for a part put in at run time; never read as a name.
pub const COMPUTED: &str = " 0 ";

/// True when a computed part stands where a table is named.
pub fn has_computed_table(sql: &str) -> bool {
    let tokens = tokenize(sql, 1);

    tokens.iter().enumerate().any(|(at, token)| {
        let names_table = !token.quoted
            && ["FROM", "JOIN", "INTO", "UPDATE", "TABLE"]
                .iter()
                .any(|word| token.text.eq_ignore_ascii_case(word));
        names_table
            && tokens
                .iter()
                .skip(at + 1)
                .skip_while(|t| !t.quoted && is_skipped_before_name(&t.text))
                // A schema and a dot may stand before the name.
                .take(3)
                .enumerate()
                .take_while(|(at, t)| at % 2 == 0 || t.text == ".")
                .any(|(_, t)| {
                    t.text
                        .split_whitespace()
                        .any(|part| part == COMPUTED.trim())
                })
    })
}

/// True when a string looks like a statement worth scanning.
pub fn looks_like_sql(text: &str) -> bool {
    let first = text
        .trim_start()
        .split(|c: char| !c.is_ascii_alphabetic())
        .next()
        .unwrap_or_default();
    // "Select a file from the list" is a sentence.
    if first.starts_with(|c: char| c.is_ascii_uppercase())
        && first.ends_with(|c: char| c.is_ascii_lowercase())
    {
        return false;
    }

    match first.to_ascii_uppercase().as_str() {
        "SELECT" => contains_word(text, "FROM"),
        "WITH" => contains_word(text, "SELECT") || contains_word(text, "UPDATE"),
        "INSERT" => contains_word(text, "INTO"),
        "UPDATE" => contains_word(text, "SET"),
        "DELETE" => contains_word(text, "FROM"),
        // `truncate text-sm` is a list of CSS classes.
        "TRUNCATE" => first == "TRUNCATE",
        "CREATE" | "ALTER" | "DROP" => contains_word(text, "TABLE"),
        _ => false,
    }
}

fn contains_word(text: &str, word: &str) -> bool {
    text.split(|c: char| !c.is_ascii_alphanumeric() && c != '_')
        .any(|part| part.eq_ignore_ascii_case(word))
}

pub fn table_uses(sql: &str, first_line: u32) -> BTreeSet<TableUse> {
    let tokens = tokenize(sql, first_line);
    let common_tables = common_table_names(&tokens);
    let mut uses = BTreeSet::new();

    for (index, token) in tokens.iter().enumerate() {
        if token.quoted {
            continue;
        }

        let word = token.text.to_ascii_uppercase();
        let previous = index
            .checked_sub(1)
            .and_then(|i| tokens.get(i))
            .map(|t| t.text.to_ascii_uppercase())
            .unwrap_or_default();

        let (action, name_at) = match word.as_str() {
            "FROM" if previous == "DELETE" => (TableAction::Deletes, index + 1),
            // `IS DISTINCT FROM x` compares values.
            "FROM" if previous == "DISTINCT" => continue,
            "FROM" | "JOIN" => (TableAction::Reads, index + 1),
            "INTO" => (TableAction::Writes, index + 1),
            "UPDATE" if matches!(previous.as_str(), "FOR" | "DO" | "ON" | "KEY") => continue,
            "UPDATE" if marks_deleted(&tokens, index) => (TableAction::SoftDeletes, index + 1),
            "UPDATE" => (TableAction::Writes, index + 1),
            "TRUNCATE" => (TableAction::Deletes, index + 1),
            // A view counts as a table: queries cannot tell them apart.
            "TABLE" | "VIEW" => match statement_verb(&tokens, index) {
                Some("CREATE") => (TableAction::CreatesTable, index + 1),
                Some("ALTER") => (TableAction::AltersTable, index + 1),
                Some("DROP") => (TableAction::DropsTable, index + 1),
                _ => continue,
            },
            _ => continue,
        };

        let mut at = name_at;
        while tokens
            .get(at)
            .is_some_and(|t| !t.quoted && is_skipped_before_name(&t.text))
        {
            at += 1;
        }

        let Some(name) = table_name(&tokens, at) else {
            continue;
        };

        if common_tables.contains(&name.to_ascii_lowercase()) {
            continue;
        }

        uses.insert(TableUse {
            table: name,
            action,
            line: token.line,
        });
    }

    uses
}

/// The verb of `CREATE OR REPLACE VIEW` or `DROP MATERIALIZED VIEW`, seen from
/// the last word.
fn statement_verb(tokens: &[Token], object_at: usize) -> Option<&'static str> {
    tokens
        .iter()
        .take(object_at)
        .rev()
        .take_while(|t| t.text != ";" && !t.quoted)
        .take(4)
        .find_map(|t| {
            ["CREATE", "ALTER", "DROP"]
                .into_iter()
                .find(|verb| t.text.eq_ignore_ascii_case(verb))
        })
}

/// Tables and views a migration makes or gives a new name.
pub fn created_tables(sql: &str) -> BTreeSet<String> {
    let tokens = tokenize(sql, 1);
    let is_word = |at: Option<usize>, words: &[&str]| {
        at.and_then(|at| tokens.get(at))
            .is_some_and(|t| words.iter().any(|w| t.text.eq_ignore_ascii_case(w)))
    };

    (0..tokens.len())
        .filter_map(|at| {
            let makes = is_word(Some(at), &["TABLE", "VIEW"])
                && statement_verb(&tokens, at) == Some("CREATE");
            let renames = is_word(Some(at), &["TO"])
                && is_word(at.checked_sub(1), &["RENAME"])
                && !is_word(at.checked_sub(2), &["COLUMN"]);
            if !makes && !renames {
                return None;
            }

            let mut name = at + 1;
            while tokens
                .get(name)
                .is_some_and(|t| !t.quoted && is_skipped_before_name(&t.text))
            {
                name += 1;
            }
            table_name(&tokens, name)
        })
        .collect()
}

/// PostgreSQL and SQLite describe themselves in these.
pub fn is_catalog(table: &str) -> bool {
    table.starts_with("pg_") || table.starts_with("sqlite_")
}

/// `UPDATE t SET deleted_at = now()`; clearing the mark is an ordinary write.
fn marks_deleted(tokens: &[Token], update_at: usize) -> bool {
    let assignments = tokens
        .iter()
        .skip(update_at)
        .skip_while(|t| !t.text.eq_ignore_ascii_case("SET"))
        .take_while(|t| !t.text.eq_ignore_ascii_case("WHERE"));
    let words: Vec<String> = assignments
        .map(|t| t.text.replace('_', "").to_ascii_lowercase())
        .collect();

    words.windows(2).any(|pair| {
        let [column, value] = pair else {
            return false;
        };
        matches!(column.as_str(), "deletedat" | "isdeleted" | "deleted")
            && !matches!(value.as_str(), "null" | "false" | ",")
    })
}

fn is_skipped_before_name(word: &str) -> bool {
    ["ONLY", "TABLE", "IF", "NOT", "EXISTS", "LATERAL"]
        .iter()
        .any(|skipped| word.eq_ignore_ascii_case(skipped))
}

/// Reads `name`, `"Name"` or `schema.name`; drops the schema.
fn table_name(tokens: &[Token], at: usize) -> Option<String> {
    let first = tokens.get(at)?;
    let mut name = first;

    if tokens.get(at + 1).is_some_and(|t| t.text == ".") {
        name = tokens.get(at + 2)?;
    }

    let followed_by_call = tokens
        .get(at + 1)
        .is_some_and(|t| t.text == "(" && t.line == first.line);
    let is_name = name
        .text
        .chars()
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic() || c == '_');
    let is_keyword = !name.quoted
        && ["SELECT", "UNNEST", "VALUES", "SET", "WHERE"]
            .iter()
            .any(|keyword| name.text.eq_ignore_ascii_case(keyword));

    // `FROM generate_series(...)` reads a function; `INSERT INTO t (...)` names a table.
    let reads_function = followed_by_call
        && at
            .checked_sub(1)
            .and_then(|i| tokens.get(i))
            .is_some_and(|t| {
                ["FROM", "JOIN", "LATERAL"]
                    .iter()
                    .any(|word| t.text.eq_ignore_ascii_case(word))
            });

    // PostgreSQL folds a name without quotes to lower case.
    let folded = if name.quoted {
        name.text.clone()
    } else {
        name.text.to_ascii_lowercase()
    };
    (is_name && !is_keyword && !reads_function).then_some(folded)
}

fn common_table_names(tokens: &[Token]) -> BTreeSet<String> {
    let mut names = BTreeSet::new();

    for (index, token) in tokens.iter().enumerate() {
        if !token.text.eq_ignore_ascii_case("AS") {
            continue;
        }

        let mut next = index + 1;
        while tokens.get(next).is_some_and(|t| {
            t.text.eq_ignore_ascii_case("NOT") || t.text.eq_ignore_ascii_case("MATERIALIZED")
        }) {
            next += 1;
        }

        if tokens.get(next).is_none_or(|t| t.text != "(") {
            continue;
        }

        // `name AS (` or `name (a, b) AS (`.
        let mut before = index.checked_sub(1);
        if before
            .and_then(|i| tokens.get(i))
            .is_some_and(|t| t.text == ")")
        {
            while let Some(i) = before {
                before = i.checked_sub(1);
                if tokens.get(i).is_some_and(|t| t.text == "(") {
                    break;
                }
            }
        }

        if let Some(name) = before.and_then(|i| tokens.get(i)) {
            names.insert(name.text.to_ascii_lowercase());
        }
    }

    names
}

fn tokenize(sql: &str, first_line: u32) -> Vec<Token> {
    let mut tokens = Vec::new();
    let mut line = first_line;
    let mut chars = sql.chars().peekable();

    while let Some(c) = chars.next() {
        match c {
            '\n' => line += 1,
            '-' if chars.peek() == Some(&'-') => {
                for skipped in chars.by_ref() {
                    if skipped == '\n' {
                        line += 1;
                        break;
                    }
                }
            }
            '/' if chars.peek() == Some(&'*') => {
                let mut star = false;
                for skipped in chars.by_ref() {
                    if skipped == '\n' {
                        line += 1;
                    }
                    if star && skipped == '/' {
                        break;
                    }
                    star = skipped == '*';
                }
            }
            '\'' => {
                for skipped in chars.by_ref() {
                    if skipped == '\n' {
                        line += 1;
                    }
                    if skipped == '\'' {
                        break;
                    }
                }
            }
            '"' => {
                let mut text = String::new();
                for part in chars.by_ref() {
                    if part == '"' {
                        break;
                    }
                    text.push(part);
                }
                tokens.push(Token {
                    text,
                    quoted: true,
                    line,
                });
            }
            c if c.is_ascii_alphanumeric() || c == '_' => {
                let mut text = String::from(c);
                while let Some(&part) = chars.peek() {
                    if !part.is_ascii_alphanumeric() && part != '_' {
                        break;
                    }
                    text.push(part);
                    chars.next();
                }
                tokens.push(Token {
                    text,
                    quoted: false,
                    line,
                });
            }
            '(' | ')' | '.' | ',' | ';' => tokens.push(Token {
                text: c.to_string(),
                quoted: false,
                line,
            }),
            _ => {}
        }
    }

    tokens
}
