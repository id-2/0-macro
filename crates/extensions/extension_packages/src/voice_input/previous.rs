//! Previous release (0.1.0) of `rox.voice-input` for rollback compatibility.

use super::{AudioPayload, PackageError, ResolvedProvider, Transcript, VoiceInput, VoiceInputHost};

pub const PACKAGE_ID: &str = "rox.voice-input";
pub const VERSION: &str = "0.1.0";
pub const ADAPTER_SCHEME: &str = super::ADAPTER_SCHEME;
pub const HANDLERS: &[&str] = super::HANDLERS;

pub fn transcribe_recording<H: VoiceInputHost>(
    host: &mut H,
    provider: ResolvedProvider,
    audio: &AudioPayload,
) -> Result<Transcript, PackageError> {
    VoiceInput::transcribe_recording(host, provider, audio)
}
