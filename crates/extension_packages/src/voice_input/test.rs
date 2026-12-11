use super::*;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};

struct FakeVoiceHost {
    mic_granted: bool,
    cloud_consent: bool,
    local_ready: bool,
    pref: ProviderPreference,
    aborted: bool,
    permissions: BTreeSet<String>,
    storage: BTreeMap<String, Value>,
    local_calls: usize,
    cloud_calls: Vec<String>,
    local_should_fail: bool,
}

impl FakeVoiceHost {
    fn new() -> Self {
        Self {
            mic_granted: true,
            cloud_consent: true,
            local_ready: false,
            pref: ProviderPreference::Auto,
            aborted: false,
            permissions: BTreeSet::from([
                "files.read".to_owned(),
                "network.connect".to_owned(),
                "connections.use".to_owned(),
                "profile.read".to_owned(),
            ]),
            storage: BTreeMap::new(),
            local_calls: 0,
            cloud_calls: Vec::new(),
            local_should_fail: false,
        }
    }
}

impl VoiceInputHost for FakeVoiceHost {
    fn has_microphone_permission(&self) -> bool {
        self.mic_granted
    }
    fn has_cloud_upload_consent(&self) -> bool {
        self.cloud_consent
    }
    fn has_permission(&self, capability: &str) -> bool {
        self.permissions.contains(capability)
    }
    fn is_local_model_ready(&self) -> bool {
        self.local_ready
    }
    fn provider_preference(&self) -> ProviderPreference {
        self.pref
    }
    fn language(&self) -> String {
        "auto".to_owned()
    }
    fn is_aborted(&self) -> bool {
        self.aborted
    }
    fn storage_get(&self, key: &str) -> Option<Value> {
        self.storage.get(key).cloned()
    }
    fn storage_set(&mut self, key: &str, value: Value) -> Result<(), PackageError> {
        self.storage.insert(key.to_owned(), value);
        Ok(())
    }
    fn storage_delete(&mut self, key: &str) -> Result<(), PackageError> {
        self.storage.remove(key);
        Ok(())
    }
    fn storage_list(&self, prefix: &str) -> Vec<String> {
        self.storage
            .keys()
            .filter(|k| k.starts_with(prefix))
            .cloned()
            .collect()
    }
    fn recognize_local(
        &mut self,
        _audio: &AudioPayload,
        _language: &str,
    ) -> Result<String, PackageError> {
        self.local_calls += 1;
        if self.local_should_fail {
            return Err(PackageError::new("service_error", "local inference failed"));
        }
        Ok("local test recording".to_owned())
    }
    fn transcribe_cloud(
        &mut self,
        route: &str,
        _audio: &AudioPayload,
        _language: &str,
    ) -> Result<String, PackageError> {
        self.cloud_calls.push(route.to_owned());
        Ok("test recording".to_owned())
    }
    fn download_model_artifact(&mut self) -> Result<(Vec<u8>, String), PackageError> {
        let bytes = b"fake-onnx-model-weights".to_vec();
        let digest = hex::encode(Sha256::digest(&bytes));
        Ok((bytes, digest))
    }
}

fn sample_wav() -> AudioPayload {
    AudioPayload {
        mime_type: "audio/wav".to_owned(),
        duration_secs: 3,
        bytes: b"RIFF....WAVEfmt ".to_vec(),
    }
}

#[test]
fn acceptance_consented_cloud_and_local_transcription_into_draft() {
    let mut host = FakeVoiceHost::new();
    let resolved = VoiceInput::resolve_provider(&host).expect("resolve cloud");
    assert_eq!(resolved, ResolvedProvider::RoxCloud);

    let out = VoiceInput::transcribe_recording(&mut host, resolved, &sample_wav())
        .expect("transcribe via /dictation/transcribe");
    assert_eq!(out.text, "test recording");
    assert!(out.inserted_as_draft_only);
    assert_eq!(host.cloud_calls, vec!["/dictation/transcribe".to_owned()]);

    // When local model is ready, auto picks local first (0 cloud uploads)
    host.local_ready = true;
    let local_res = VoiceInput::resolve_provider(&host).expect("resolve local");
    assert_eq!(local_res, ResolvedProvider::Local);
    let local_out = VoiceInput::transcribe_recording(&mut host, local_res, &sample_wav())
        .expect("local transcribe");
    assert_eq!(local_out.text, "local test recording");
    assert_eq!(host.local_calls, 1);
    assert_eq!(host.cloud_calls.len(), 1);
}

#[test]
fn negative_without_permission_mic_and_upload_disabled_and_no_silent_cloud_fallback() {
    let mut host = FakeVoiceHost::new();
    host.mic_granted = false;
    host.cloud_consent = false;
    host.permissions.clear();

    assert_eq!(
        VoiceInput::resolve_provider(&host).unwrap_err().code,
        "permission_denied"
    );
    let mic_err =
        VoiceInput::transcribe_recording(&mut host, ResolvedProvider::RoxCloud, &sample_wav())
            .expect_err("mic denied");
    assert_eq!(mic_err.code, "permission_denied");
    assert!(host.cloud_calls.is_empty());
    assert_eq!(host.local_calls, 0);

    // Local failure MUST NOT silently fall back to cloud even if cloud consent is on
    let mut local_fail = FakeVoiceHost::new();
    local_fail.local_ready = true;
    local_fail.local_should_fail = true;
    let err =
        VoiceInput::transcribe_recording(&mut local_fail, ResolvedProvider::Local, &sample_wav())
            .expect_err("local failure must stay failed");
    assert_eq!(err.code, "service_error");
    assert!(
        local_fail.cloud_calls.is_empty(),
        "audio must never silently switch to cloud"
    );
}

#[test]
fn cleanup_prepare_model_and_delete_data_and_010_compat() {
    let mut host = FakeVoiceHost::new();
    let sha = VoiceInput::prepare_model(&mut host).expect("prepare model");
    assert_eq!(sha.len(), 64);

    let prev = previous::transcribe_recording(&mut host, ResolvedProvider::RoxCloud, &sample_wav())
        .expect("0.1.0 compat");
    assert_eq!(prev.text, "test recording");

    let removed = VoiceInput::delete_data(&mut host).expect("delete-data");
    assert_eq!(removed, 1);
    assert!(host.storage_list("voice/").is_empty());
}
