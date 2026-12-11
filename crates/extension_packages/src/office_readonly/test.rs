use super::*;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

struct FakeOfficeHost {
    permissions: BTreeSet<String>,
    fallback: FallbackMode,
    files: BTreeMap<String, OfficeFileRecord>,
    storage: BTreeMap<String, Value>,
    read_calls: usize,
}

impl FakeOfficeHost {
    fn new() -> Self {
        let mut files = BTreeMap::new();
        for (id, name, payload) in [
            (
                "doc-1",
                "sample.docx",
                b"PK\x03\x04word/document.xml".as_slice(),
            ),
            (
                "doc-2",
                "sample.xlsx",
                b"PK\x03\x04xl/workbook.xml".as_slice(),
            ),
            (
                "doc-3",
                "sample.pptx",
                b"PK\x03\x04ppt/presentation.xml".as_slice(),
            ),
            ("doc-bad", "notes.txt", b"plain text not zip".as_slice()),
        ] {
            files.insert(
                id.to_owned(),
                OfficeFileRecord {
                    id: id.to_owned(),
                    filename: name.to_owned(),
                    bytes: payload.to_vec(),
                },
            );
        }
        Self {
            permissions: BTreeSet::from(["documents.read".to_owned(), "files.read".to_owned()]),
            fallback: FallbackMode::Pdf,
            files,
            storage: BTreeMap::new(),
            read_calls: 0,
        }
    }
}

impl OfficeReadonlyHost for FakeOfficeHost {
    fn has_permission(&self, capability: &str) -> bool {
        self.permissions.contains(capability)
    }
    fn fallback_mode(&self) -> FallbackMode {
        self.fallback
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
    fn read_document_bytes(&mut self, document_id: &str) -> Result<OfficeFileRecord, PackageError> {
        self.read_calls += 1;
        self.files
            .get(document_id)
            .cloned()
            .ok_or_else(|| PackageError::new("not_found", "document not found"))
    }
}

#[test]
fn acceptance_open_docx_xlsx_pptx_readonly_and_source_files_remain_unmodified() {
    let mut host = FakeOfficeHost::new();
    let before_hashes: BTreeMap<String, String> = ["doc-1", "doc-2", "doc-3"]
        .iter()
        .map(|id| ((*id).to_owned(), sha256_hex(&host.files[*id].bytes)))
        .collect();

    let p_docx = OfficeReadonly::open_preview(&mut host, "doc-1", ViewerPlatform::Desktop, false)
        .expect("docx");
    let p_xlsx = OfficeReadonly::open_preview(&mut host, "doc-2", ViewerPlatform::Desktop, false)
        .expect("xlsx");
    let p_pptx = OfficeReadonly::open_preview(&mut host, "doc-3", ViewerPlatform::Desktop, false)
        .expect("pptx");

    assert_eq!(p_docx.format, OfficeFormat::Docx);
    assert_eq!(p_docx.strategy, RenderStrategy::RoxDocxReadonly);
    assert_eq!(p_xlsx.format, OfficeFormat::Xlsx);
    assert_eq!(p_xlsx.strategy, RenderStrategy::RoxXlsxReadonly);
    assert_eq!(p_pptx.format, OfficeFormat::Pptx);
    assert_eq!(p_pptx.strategy, RenderStrategy::RoxPptxReadonly);

    for plan in [&p_docx, &p_xlsx, &p_pptx] {
        assert!(!plan.can_edit);
        assert!(!plan.sync_session_enabled);
        assert_eq!(plan.fallback_reason, None);
        assert_eq!(plan.source_sha256, before_hashes[&plan.document_id]);
        assert_eq!(
            sha256_hex(&host.files[&plan.document_id].bytes),
            before_hashes[&plan.document_id]
        );
    }
}

#[test]
fn negative_unsupported_platform_opens_fallback_and_missing_perm_fetches_zero_bytes() {
    let mut host = FakeOfficeHost::new();
    let before = sha256_hex(&host.files["doc-1"].bytes);

    // Unsupported mobile platform -> PDF fallback, source unchanged
    let mobile =
        OfficeReadonly::open_preview(&mut host, "doc-1", ViewerPlatform::Ios, false).expect("ios");
    assert_eq!(mobile.strategy, RenderStrategy::FallbackPdf);
    assert_eq!(
        mobile.fallback_reason.as_deref(),
        Some("error_unsupported_platform")
    );
    assert!(!mobile.can_edit);
    assert_eq!(sha256_hex(&host.files["doc-1"].bytes), before);

    // Unsupported format rejected
    let bad_fmt = OfficeReadonly::open_preview(&mut host, "doc-bad", ViewerPlatform::Web, false)
        .expect_err("txt rejected");
    assert_eq!(bad_fmt.code, "unsupported_format");

    // Without permission -> 0 reads
    host.permissions.clear();
    let reads_before = host.read_calls;
    let denied = OfficeReadonly::open_preview(&mut host, "doc-1", ViewerPlatform::Web, false)
        .expect_err("denied");
    assert_eq!(denied.code, "permission_denied");
    assert_eq!(host.read_calls, reads_before);
}

#[test]
fn cleanup_delete_data_keeps_source_files_intact_and_010_compat() {
    let mut host = FakeOfficeHost::new();
    let prev =
        previous::open_preview(&mut host, "doc-1", ViewerPlatform::Web).expect("0.1.0 compat");
    assert!(!prev.can_edit);

    let removed = OfficeReadonly::delete_data(&mut host).expect("delete-data");
    assert_eq!(removed, 1);
    assert!(host.storage_list("office/").is_empty());
    // Source documents are untouched
    assert_eq!(host.files.len(), 4);
}
