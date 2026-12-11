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

pub mod previous;

#[cfg(test)]
mod test;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use sha2::{Digest, Sha256};

pub const PACKAGE_ID: &str = "rox.voice-input";
pub const VERSION: &str = "0.1.1";
pub const ADAPTER_SCHEME: &str = "local-stt";
pub const DICTATION_ROUTE: &str = "/dictation/transcribe";
pub const HANDLERS: &[&str] = &["localRecognizerAdapter", "prepareModel"];

pub const MAX_AUDIO_BYTES: usize = 8 * 1024 * 1024;
pub const MAX_AUDIO_SECONDS: u32 = 299;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PackageError {
    pub code: &'static str,
    pub detail: String,
}

impl PackageError {
    pub fn new(code: &'static str, detail: impl Into<String>) -> Self {
        Self {
            code,
            detail: detail.into(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ProviderPreference {
    Auto,
    Local,
    RoxCloud,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ResolvedProvider {
    Local,
    RoxCloud,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AudioPayload {
    pub mime_type: String,
    pub duration_secs: u32,
    pub bytes: Vec<u8>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Transcript {
    pub text: String,
    pub provider: ResolvedProvider,
    pub audio_seconds: u32,
    pub inserted_as_draft_only: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiagnosticIssue {
    pub code: String,
    pub message_key: String,
}

pub trait VoiceInputHost {
    fn has_microphone_permission(&self) -> bool;
    fn has_cloud_upload_consent(&self) -> bool;
    fn has_permission(&self, capability: &str) -> bool;
    fn is_local_model_ready(&self) -> bool;
    fn provider_preference(&self) -> ProviderPreference;
    fn language(&self) -> String;
    fn is_aborted(&self) -> bool;
    fn storage_get(&self, key: &str) -> Option<Value>;
    fn storage_set(&mut self, key: &str, value: Value) -> Result<(), PackageError>;
    fn storage_delete(&mut self, key: &str) -> Result<(), PackageError>;
    fn storage_list(&self, prefix: &str) -> Vec<String>;

    /// Local desktop recognizer port (never uploads audio over the network).
    fn recognize_local(
        &mut self,
        audio: &AudioPayload,
        language: &str,
    ) -> Result<String, PackageError>;

    /// Consented Rox cloud dictation route (`/dictation/transcribe`).
    fn transcribe_cloud(
        &mut self,
        route: &str,
        audio: &AudioPayload,
        language: &str,
    ) -> Result<String, PackageError>;

    /// Download and verify local model artifact (cancellable).
    fn download_model_artifact(&mut self) -> Result<(Vec<u8>, String), PackageError>;
}

pub fn validate_audio(audio: &AudioPayload) -> Result<(), PackageError> {
    if audio.bytes.is_empty() {
        return Err(PackageError::new("invalid_audio", "audio payload is empty"));
    }
    if audio.bytes.len() > MAX_AUDIO_BYTES {
        return Err(PackageError::new(
            "recording_too_large",
            "audio exceeds 8 MiB limit",
        ));
    }
    if audio.duration_secs > MAX_AUDIO_SECONDS {
        return Err(PackageError::new(
            "recording_too_long",
            "recording exceeds 299 second limit",
        ));
    }
    Ok(())
}

pub struct VoiceInput;

impl VoiceInput {
    /// Resolves provider BEFORE recording starts. Never switches provider later.
    pub fn resolve_provider<H: VoiceInputHost>(host: &H) -> Result<ResolvedProvider, PackageError> {
        let local_ready = host.is_local_model_ready();
        let cloud_ready = host.has_cloud_upload_consent()
            && host.has_permission("network.connect")
            && host.has_permission("connections.use");

        match host.provider_preference() {
            ProviderPreference::Local => {
                if local_ready {
                    Ok(ResolvedProvider::Local)
                } else {
                    Err(PackageError::new(
                        "model_missing",
                        "local speech model is not ready",
                    ))
                }
            }
            ProviderPreference::RoxCloud => {
                if cloud_ready {
                    Ok(ResolvedProvider::RoxCloud)
                } else {
                    Err(PackageError::new(
                        "permission_denied",
                        "cloud audio upload consent or permission is missing",
                    ))
                }
            }
            ProviderPreference::Auto => {
                if local_ready {
                    Ok(ResolvedProvider::Local)
                } else if cloud_ready {
                    Ok(ResolvedProvider::RoxCloud)
                } else {
                    Err(PackageError::new(
                        "permission_denied",
                        "neither local model nor consented cloud dictation is available",
                    ))
                }
            }
        }
    }

    /// Transcribe recorded microphone audio into a draft string (NEVER sends a message).
    pub fn transcribe_recording<H: VoiceInputHost>(
        host: &mut H,
        provider: ResolvedProvider,
        audio: &AudioPayload,
    ) -> Result<Transcript, PackageError> {
        if !host.has_microphone_permission() {
            return Err(PackageError::new(
                "permission_denied",
                "microphone permission is off",
            ));
        }
        Self::run_transcribe(host, provider, audio)
    }

    /// Transcribe a user-picked audio file into a draft string (requires `files.read`).
    pub fn transcribe_file<H: VoiceInputHost>(
        host: &mut H,
        provider: ResolvedProvider,
        audio: &AudioPayload,
    ) -> Result<Transcript, PackageError> {
        if !host.has_permission("files.read") {
            return Err(PackageError::new(
                "permission_denied",
                "files.read permission is required",
            ));
        }
        Self::run_transcribe(host, provider, audio)
    }

    fn run_transcribe<H: VoiceInputHost>(
        host: &mut H,
        provider: ResolvedProvider,
        audio: &AudioPayload,
    ) -> Result<Transcript, PackageError> {
        validate_audio(audio)?;
        if host.is_aborted() {
            return Err(PackageError::new("aborted", "transcription aborted"));
        }
        let lang = host.language();
        let text = match provider {
            ResolvedProvider::Local => {
                if !host.is_local_model_ready() {
                    return Err(PackageError::new("model_missing", "local model missing"));
                }
                // Strictly NO fallback to cloud if local recognition errors!
                host.recognize_local(audio, &lang)?
            }
            ResolvedProvider::RoxCloud => {
                if !host.has_cloud_upload_consent() || !host.has_permission("network.connect") {
                    return Err(PackageError::new(
                        "permission_revoked",
                        "cloud audio upload consent revoked before upload",
                    ));
                }
                host.transcribe_cloud(DICTATION_ROUTE, audio, &lang)?
            }
        };
        if host.is_aborted() {
            return Err(PackageError::new(
                "aborted",
                "consent revoked during finishing; inserting nothing",
            ));
        }
        Ok(Transcript {
            text,
            provider,
            audio_seconds: audio.duration_secs,
            inserted_as_draft_only: true,
        })
    }

    /// Background preparation task: downloads local model and verifies pinned SHA-256.
    pub fn prepare_model<H: VoiceInputHost>(host: &mut H) -> Result<String, PackageError> {
        if !host.has_permission("network.connect") {
            return Err(PackageError::new(
                "permission_denied",
                "network.connect required to download model",
            ));
        }
        if host.is_aborted() {
            return Err(PackageError::new("aborted", "model preparation cancelled"));
        }
        let (bytes, expected_sha256) = host.download_model_artifact()?;
        let actual_sha256 = hex::encode(Sha256::digest(&bytes));
        if actual_sha256 != expected_sha256 {
            return Err(PackageError::new(
                "integrity_mismatch",
                "downloaded model SHA-256 mismatch",
            ));
        }
        host.storage_set(
            "voice/model-state",
            serde_json::json!({
                "ready": true,
                "sha256": actual_sha256,
                "bytes": bytes.len(),
            }),
        )?;
        Ok(actual_sha256)
    }

    pub fn delete_data<H: VoiceInputHost>(host: &mut H) -> Result<usize, PackageError> {
        let keys = host.storage_list("voice/");
        for key in &keys {
            host.storage_delete(key)?;
        }
        Ok(keys.len())
    }

    pub fn diagnose<H: VoiceInputHost>(host: &H) -> Vec<DiagnosticIssue> {
        let mut issues = Vec::new();
        if Self::resolve_provider(host).is_err() {
            issues.push(DiagnosticIssue {
                code: "no_provider_ready".to_owned(),
                message_key: "diag_no_provider_ready".to_owned(),
            });
        }
        issues
    }
}
