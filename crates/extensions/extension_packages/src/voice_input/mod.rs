//! Server module of `rox.voice-input` (D21, current release 0.1.1).
//!
//! Resolves the speech-to-text provider BEFORE recording starts (`local` first
//! in `auto` mode, or `rox-cloud` via `/dictation/transcribe` ONLY when explicit
//! consent + permission are granted). Never silently switches providers if the
//! chosen provider fails. Without permission, microphone capture and cloud
//! audio upload remain completely disabled.
//!
//! Adapted from `@deepseek-ai/dsh-experimental-voice-input-bundle` (MIT, commit
//! `da0d9842537f4ce472691d53ad9467eaa5a0b0a8`). Notice: `extensions/rox.voice-input/NOTICE`.

mod impls;
pub mod previous;
#[cfg(test)]
mod test;

pub use impls::*;
