//! Server side of `rox.open-design`: the agent tools `choose-template` and
//! `create-deck`, and the input and output of `read-deck` and `edit-deck`.
//!
//! `choose-template` and `create-deck` are pure: they check the input and
//! return what the package's chat cards act on. The template picker card sends
//! the person's pick back as the next input of the session; the deck card
//! creates the deck document in the web app (`Host.documents.create`) once per
//! call and opens it beside the chat, so a repeated call has no second effect.
//!
//! `read-deck` and `edit-deck` run in the document service, which reads the
//! deck file and saves the edited one as a new version; this module only
//! turns the deck into text and applies exact text changes.

mod deck_text;
#[cfg(test)]
mod test;

pub use deck_text::{EditError, Replacement, deck_text, replace_text};
use serde_json::{Value, json};

/// Package id of the manifest.
pub const PACKAGE_ID: &str = "rox.open-design";
/// Contribution id and handler of the template picker tool.
pub const TOOL_CHOOSE_TEMPLATE: &str = "choose-template";
pub const HANDLER_CHOOSE_TEMPLATE: &str = "toolChooseTemplate";
/// Contribution id and handler of the deck tool.
pub const TOOL_CREATE_DECK: &str = "create-deck";
pub const HANDLER_CREATE_DECK: &str = "toolCreateDeck";
/// Contribution id and handler of the deck reading tool.
pub const TOOL_READ_DECK: &str = "read-deck";
pub const HANDLER_READ_DECK: &str = "toolReadDeck";
/// Contribution id and handler of the deck text editing tool.
pub const TOOL_EDIT_DECK: &str = "edit-deck";
pub const HANDLER_EDIT_DECK: &str = "toolEditDeck";

/// The file type of an Open Design deck document.
pub const DECK_FILE_TYPE: &str = "oddeck";
/// Most deck text `read-deck` returns, in bytes.
pub const MAX_DECK_TEXT_BYTES: usize = 12 * 1024;
/// Most changes in one `edit-deck` call.
pub const MAX_REPLACEMENTS: usize = 50;
/// Longest `find` or `replace`, in characters.
pub const MAX_REPLACEMENT_CHARS: usize = 2000;
/// Largest deck file `read-deck` and `edit-deck` open, in bytes.
pub const MAX_DECK_BYTES: usize = 8 * 1024 * 1024;

/// Longest topic, in characters, as the manifest's input schema.
pub const MAX_TOPIC_CHARS: usize = 500;
/// Longest deck title, in characters, as the manifest's input schema.
pub const MAX_TITLE_CHARS: usize = 200;

/// The vendored templates (`design-templates/html-ppt-<id>`), id and name.
pub const TEMPLATES: &[(&str, &str)] = &[
    ("zhangzara-8-bit-orbit", "8-Bit Orbit"),
    ("zhangzara-biennale-yellow", "Biennale Yellow"),
    ("zhangzara-block-frame", "BlockFrame"),
    ("zhangzara-blue-professional", "Blue Professional"),
    ("zhangzara-bold-poster", "Bold Poster"),
    ("zhangzara-broadside", "Broadside"),
    ("zhangzara-capsule", "Capsule"),
    ("zhangzara-cartesian", "Cartesian"),
    ("zhangzara-cobalt-grid", "Cobalt Grid"),
    ("zhangzara-coral", "Coral"),
    ("zhangzara-creative-mode", "Creative Mode"),
    ("zhangzara-daisy-days", "Daisy Days"),
    ("zhangzara-editorial-tri-tone", "Editorial Tri-Tone"),
    ("zhangzara-grove", "Grove"),
    ("zhangzara-long-table", "Long Table"),
    ("zhangzara-mat", "Mat"),
    ("zhangzara-monochrome", "Monochrome"),
    ("zhangzara-neo-grid-bold", "Neo-Grid Bold"),
    (
        "zhangzara-peoples-platform",
        "People's Platform (Block & Bold)",
    ),
    ("zhangzara-pin-and-paper", "Pin & Paper"),
    ("zhangzara-pink-script", "Pink Script — After Hours"),
    ("zhangzara-playful", "Playful"),
    ("zhangzara-raw-grid", "Raw Grid"),
    ("zhangzara-retro-windows", "Retro Windows"),
    ("zhangzara-retro-zine", "Retro Zine"),
    ("zhangzara-sakura-chroma", "Sakura Chroma"),
    ("zhangzara-scatterbrain", "Scatterbrain"),
    ("zhangzara-signal", "Signal"),
    ("zhangzara-soft-editorial", "Soft Editorial"),
    ("zhangzara-stencil-tablet", "Stencil & Tablet"),
    ("zhangzara-studio", "Studio"),
    ("zhangzara-vellum", "Vellum"),
];

/// Why a call was refused: always malformed input.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InvalidInput(pub &'static str);

/// What a tool returns: text for the model and data for the chat card.
#[derive(Debug, Clone, PartialEq)]
pub struct ToolOutput {
    pub text: String,
    pub data: Value,
}

fn text_field(input: &Value, key: &'static str, max_chars: usize) -> Result<String, InvalidInput> {
    let value = input
        .get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .ok_or(InvalidInput(key))?;
    if value.is_empty() || value.chars().count() > max_chars {
        return Err(InvalidInput(key));
    }
    Ok(value.to_owned())
}

/// `choose-template`: the topic for the picker card, and the template list
/// so the model can also pick one itself when asked to.
pub fn choose_template(input: &Value) -> Result<ToolOutput, InvalidInput> {
    let topic = text_field(input, "topic", MAX_TOPIC_CHARS)?;
    let list = TEMPLATES
        .iter()
        .map(|(id, name)| format!("{id} ({name})"))
        .collect::<Vec<_>>()
        .join(", ");
    Ok(ToolOutput {
        text: format!(
            "The template gallery is shown to the person. Wait for their pick; it arrives as the next input with the template id and the topic. Templates: {list}."
        ),
        data: json!({ "topic": topic }),
    })
}

/// `create-deck`: the checked template id and title for the deck card, which
/// creates the document and opens the editor.
pub fn create_deck(input: &Value) -> Result<ToolOutput, InvalidInput> {
    let template_id = input
        .get("templateId")
        .and_then(Value::as_str)
        .filter(|id| TEMPLATES.iter().any(|(known, _)| known == id))
        .ok_or(InvalidInput("templateId"))?;
    let title = text_field(input, "title", MAX_TITLE_CHARS)?;
    Ok(ToolOutput {
        text: format!(
            "The deck \"{title}\" from template {template_id} is created in the chat card and opens in the editor beside the chat. Its document id arrives as the next input once it exists."
        ),
        data: json!({ "templateId": template_id, "title": title }),
    })
}

/// The document id of a `read-deck` or `edit-deck` call.
pub fn deck_document_id(input: &Value) -> Result<String, InvalidInput> {
    input
        .get("documentId")
        .and_then(Value::as_str)
        .filter(|id| !id.is_empty() && id.len() <= 64)
        .map(str::to_owned)
        .ok_or(InvalidInput("documentId"))
}

/// The deck version an `edit-deck` call was read from.
pub fn deck_version(input: &Value) -> Result<i64, InvalidInput> {
    input
        .get("version")
        .and_then(Value::as_i64)
        .filter(|version| *version > 0)
        .ok_or(InvalidInput("version"))
}

/// The changes of an `edit-deck` call.
pub fn deck_replacements(input: &Value) -> Result<Vec<Replacement>, InvalidInput> {
    let items = input
        .get("replacements")
        .and_then(Value::as_array)
        .filter(|items| !items.is_empty() && items.len() <= MAX_REPLACEMENTS)
        .ok_or(InvalidInput("replacements"))?;
    items
        .iter()
        .map(|item| {
            let field = |key: &'static str| {
                item.get(key)
                    .and_then(Value::as_str)
                    .filter(|text| text.chars().count() <= MAX_REPLACEMENT_CHARS)
                    .map(str::to_owned)
                    .ok_or(InvalidInput("replacements"))
            };
            Ok(Replacement {
                find: field("find")?,
                replace: field("replace")?,
            })
        })
        .collect()
}

/// `read-deck`: the deck's text for the model.
pub fn read_deck_output(document_id: &str, version: i64, html: &str) -> ToolOutput {
    let text = deck_text(html, MAX_DECK_TEXT_BYTES);
    ToolOutput {
        text: format!(
            "Deck {document_id}, version {version}. Pass this version to edit-deck. Its visible text, one run per line; quote a run exactly in edit-deck:\n{text}"
        ),
        data: json!({ "documentId": document_id, "version": version }),
    }
}

/// `edit-deck`: what the model and the card learn after a saved change.
pub fn edit_deck_output(document_id: &str, version: i64, changes: usize) -> ToolOutput {
    ToolOutput {
        text: format!(
            "Saved {changes} text change(s) to deck {document_id} as version {version}. An open editor shows the new version once it reloads."
        ),
        data: json!({ "documentId": document_id, "version": version }),
    }
}

/// The model-facing reason an `edit-deck` change was refused.
pub fn edit_error_text(error: &EditError) -> String {
    match error {
        EditError::Empty(index) => format!("replacement {index}: find is empty"),
        EditError::NotFound(index) => format!(
            "replacement {index}: find is not in the deck text as one run; call read-deck and quote a run exactly"
        ),
        EditError::Ambiguous(index) => {
            format!("replacement {index}: find occurs more than once; quote more of the run")
        }
    }
}
