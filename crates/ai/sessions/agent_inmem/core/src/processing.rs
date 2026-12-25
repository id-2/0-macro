//! Where a session's conversation is processed, and pinning it there.
//!
//! Besides the model the user selected, a turn may hand the conversation to
//! helper models: the opener writes the first line of a reply, a summary model
//! condenses long conversations, and a routing classifier picks skills,
//! documentation and, on Auto, the model. Outside the runtime, others name the
//! conversation and word its live status line ([`agent_session_core::processing`]). [`Processing::Pinned`] keeps the
//! conversation on the selected model alone: no helper reads it, summaries run
//! on the selected model, and the model cannot change until the session is
//! unpinned. The runtime enforces it on every turn, whatever the client shows.

use agent_client_protocol::schema::v1::{
    SessionConfigOption, SessionConfigSelectOption, SessionConfigValueId,
};
use serde::Serialize;

pub use agent_session_core::processing::PROCESSING_CONFIG_ID;
use agent_session_core::processing::{ACTIVITY_MODEL, PROCESSING_PINNED, TITLE_MODEL};

use crate::auto_model::{HIGH_MODEL, MID_MODEL};
use crate::models::{AUTO_MODEL, display_name, resolve};

#[cfg(test)]
mod test;

/// Fast Rox gateway model the opener writes the first line of a reply with.
pub const OPENER_MODEL: &str = "rox/rox-r1-max";

/// The model summaries run on when the session is not pinned and pays with
/// Macro usage: fast, cheap, reads images, and has a million-token window. It
/// is the free plan's model, so every owner may use it.
pub const SUMMARY_MODEL: &str = "google/gemini-4-hydrogen";

/// Who runs an in-memory session's turns.
const EXECUTOR: &str = "rox_cloud";

/// Where an in-memory session's history is kept.
const HISTORY_STORE: &str = "rox_session_log";

/// The external recipient that stands for the routing classifier.
const ROUTING_CLASSIFIER: &str = "routing_classifier";

/// Which models may read a session's conversation.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Processing {
    /// The selected model, plus helper models and the routing classifier.
    #[default]
    Helpers,
    /// The selected model only; it cannot change while pinned.
    Pinned,
}

impl Processing {
    /// The ACP value id.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Helpers => "helpers",
            Self::Pinned => PROCESSING_PINNED,
        }
    }

    /// The processing named `value`, if it is one.
    #[must_use]
    pub fn parse(value: &str) -> Option<Self> {
        [Self::Helpers, Self::Pinned]
            .into_iter()
            .find(|processing| processing.as_str() == value)
    }

    /// Whether helper models and the routing classifier may read the
    /// conversation.
    #[must_use]
    pub const fn allows_helpers(self) -> bool {
        matches!(self, Self::Helpers)
    }

    /// Whether `model` can be pinned: Auto picks a model per turn, so there is
    /// no single model to pin to.
    #[must_use]
    pub fn can_pin(model: &str) -> bool {
        model != AUTO_MODEL
    }

    const fn label(self) -> &'static str {
        match self {
            Self::Helpers => "Rox cloud with helper models",
            Self::Pinned => "Selected model only",
        }
    }
}

/// One model that reads the conversation besides the selected one, and why.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AuxiliaryModel {
    /// What the model does with the conversation.
    pub role: &'static str,
    /// The routed model id, or [`ROUTING_CLASSIFIER`].
    pub model: &'static str,
}

/// Where a session's data goes: who runs it, which models read it, where its
/// history is kept, and which providers outside the executor receive it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Placement {
    /// Who runs the session's turns.
    pub executor: &'static str,
    /// The model the user selected.
    pub primary: String,
    /// Every other model or classifier that may read the conversation.
    pub auxiliary: Vec<AuxiliaryModel>,
    /// Where the conversation is kept.
    pub history_store: &'static str,
    /// The providers the conversation is sent to, by routed provider name.
    pub external_recipients: Vec<String>,
}

impl Placement {
    /// The placement of a session on `model` under `processing`. A session
    /// whose agent runs on its own key gets no opener, and summarizes on the
    /// key with its own model.
    #[must_use]
    pub fn of(processing: Processing, model: &str, own_key: bool) -> Self {
        let mut auxiliary = Vec::new();
        if processing.allows_helpers() {
            if model == AUTO_MODEL {
                for candidate in [resolve(AUTO_MODEL), MID_MODEL, HIGH_MODEL] {
                    auxiliary.push(AuxiliaryModel {
                        role: "auto",
                        model: candidate,
                    });
                }
            }
            if !own_key {
                auxiliary.push(AuxiliaryModel {
                    role: "opener",
                    model: OPENER_MODEL,
                });
                auxiliary.push(AuxiliaryModel {
                    role: "summary",
                    model: SUMMARY_MODEL,
                });
            }
            auxiliary.push(AuxiliaryModel {
                role: "routing",
                model: ROUTING_CLASSIFIER,
            });
            // Not paid by the agent's own key, whichever key it runs on.
            auxiliary.push(AuxiliaryModel {
                role: "title",
                model: TITLE_MODEL,
            });
            auxiliary.push(AuxiliaryModel {
                role: "activity",
                model: ACTIVITY_MODEL,
            });
        }
        let mut external_recipients = Vec::new();
        let primary = (model != AUTO_MODEL).then_some(model);
        for routed in primary
            .into_iter()
            .chain(auxiliary.iter().map(|auxiliary| auxiliary.model))
        {
            let recipient = routed
                .split_once('/')
                .map_or(routed, |(provider, _)| provider);
            if !external_recipients.iter().any(|known| known == recipient) {
                external_recipients.push(recipient.to_owned());
            }
        }
        Self {
            executor: EXECUTOR,
            primary: model.to_owned(),
            auxiliary,
            history_store: HISTORY_STORE,
            external_recipients,
        }
    }

    /// What the user reads before the session runs.
    #[must_use]
    pub fn describe(&self) -> String {
        let primary = display_name(&self.primary);
        let mut text = format!("Runs in Rox cloud on {primary}");
        if self.auxiliary.is_empty() {
            text.push_str(" only. No helper model or classifier reads the conversation.");
        } else {
            let helpers: Vec<String> = self
                .auxiliary
                .iter()
                .map(|auxiliary| match auxiliary.role {
                    "routing" => "a routing classifier".to_owned(),
                    role => format!("{} ({role})", display_name(auxiliary.model)),
                })
                .collect();
            text.push_str(&format!(". Also read by {}.", helpers.join(", ")));
        }
        text.push_str(&format!(
            " Sent to: {}. History is kept in the Rox session log.",
            self.external_recipients.join(", ")
        ));
        text
    }
}

/// The processing selector at `current`, describing where the session's data
/// goes. Pinning offers only on a model that can be pinned.
#[must_use]
pub fn processing_config_option(
    current: Processing,
    model: &str,
    own_key: bool,
) -> SessionConfigOption {
    let placement = Placement::of(current, model, own_key);
    let choices = [Processing::Helpers, Processing::Pinned]
        .into_iter()
        .filter(|choice| {
            *choice == current || choice.allows_helpers() || Processing::can_pin(model)
        })
        .map(|choice| {
            SessionConfigSelectOption::new(
                SessionConfigValueId::new(choice.as_str()),
                choice.label(),
            )
            .description(Placement::of(choice, model, own_key).describe())
        })
        .collect::<Vec<_>>();
    SessionConfigOption::select(
        PROCESSING_CONFIG_ID,
        "Processing",
        SessionConfigValueId::new(current.as_str()),
        choices,
    )
    .description(placement.describe())
    .meta(
        serde_json::to_value(&placement).ok().map(|placement| {
            serde_json::Map::from_iter([("macro.placement".to_owned(), placement)])
        }),
    )
}
