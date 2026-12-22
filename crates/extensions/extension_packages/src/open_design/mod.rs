//! Server side of `rox.open-design`: the agent tools `choose-template` and
//! `create-deck`. Both are pure: they check the input and return what the
//! package's chat cards act on. The template picker card sends the person's
//! pick back as the next input of the session; the deck card creates the deck
//! document in the web app (`Host.documents.create`) once per call and opens
//! it beside the chat. Neither tool reads or writes host data, so a repeated
//! call has no second effect.

#[cfg(test)]
mod test;

use serde_json::{Value, json};

/// Package id of the manifest.
pub const PACKAGE_ID: &str = "rox.open-design";
/// Contribution id and handler of the template picker tool.
pub const TOOL_CHOOSE_TEMPLATE: &str = "choose-template";
pub const HANDLER_CHOOSE_TEMPLATE: &str = "toolChooseTemplate";
/// Contribution id and handler of the deck tool.
pub const TOOL_CREATE_DECK: &str = "create-deck";
pub const HANDLER_CREATE_DECK: &str = "toolCreateDeck";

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
            "The deck \"{title}\" from template {template_id} is created in the chat card and opens in the editor beside the chat."
        ),
        data: json!({ "templateId": template_id, "title": title }),
    })
}
