//! Safe bounded ZIP archive reader for `rox.ext.deepseek-chat-import` (D19).
//!
//! Validates archive byte size, entry count, zip-slip path safety, symlink bits,
//! duplicate entry names, and declared entry sizes across the ENTIRE Central
//! Directory BEFORE inflating a single byte. Inflation itself is bounded by
//! `Read::take(max_entry_bytes + 1)` to defeat zip bombs with forged headers.

use std::collections::{BTreeMap, BTreeSet};
use std::io::Read;

use flate2::Crc;
use flate2::read::DeflateDecoder;

use super::PackageError;

const EOCD_SIG: u32 = 0x0605_4b50;
const CDH_SIG: u32 = 0x0201_4b50;
const LFH_SIG: u32 = 0x0403_4b50;

/// Archive security limits (matches Rox Slack import & D19 dossier defaults).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ArchiveLimits {
    pub max_upload_bytes: usize,
    pub max_entry_bytes: usize,
    pub max_zip_entries: usize,
}

impl Default for ArchiveLimits {
    fn default() -> Self {
        Self {
            max_upload_bytes: 512 * 1024 * 1024,
            max_entry_bytes: 32 * 1024 * 1024,
            max_zip_entries: 100_000,
        }
    }
}

#[derive(Clone, Debug)]
struct CentralEntry {
    compression: u16,
    crc32: u32,
    compressed_size: usize,
    uncompressed_size: usize,
    local_header_offset: usize,
}

/// Validated ZIP archive ready for bounded on-demand entry reads.
pub struct SafeZipArchive<'a> {
    bytes: &'a [u8],
    entries: BTreeMap<String, CentralEntry>,
    limits: ArchiveLimits,
    inflated_count: usize,
}

/// Check that a ZIP entry name cannot escape the archive root (zip-slip guard).
pub fn is_safe_entry_path(raw: &str) -> bool {
    if raw.is_empty() || raw.contains('\0') {
        return false;
    }
    if raw.starts_with('/') || raw.starts_with('\\') {
        return false;
    }
    // Reject Windows drive letters like `C:` or `c:\...`.
    let bytes = raw.as_bytes();
    if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
        return false;
    }
    // Normalize backslashes for traversal detection; reject any `..` or `.` segment.
    for segment in raw.split(['/', '\\']) {
        if segment == ".." || segment == "." {
            return false;
        }
    }
    true
}

impl<'a> SafeZipArchive<'a> {
    /// Validate size limits and every Central Directory entry BEFORE inflating any data.
    pub fn open(bytes: &'a [u8], limits: ArchiveLimits) -> Result<Self, PackageError> {
        if bytes.len() > limits.max_upload_bytes {
            return Err(PackageError::new(
                "deepseek-import/too-large",
                format!("archive exceeds {} bytes", limits.max_upload_bytes),
            ));
        }
        if bytes.len() < 22 {
            return Err(PackageError::new(
                "deepseek-import/unreadable-archive",
                "file is too small to be a ZIP archive",
            ));
        }

        let eocd_pos = find_eocd(bytes).ok_or_else(|| {
            PackageError::new(
                "deepseek-import/unreadable-archive",
                "missing ZIP end-of-central-directory record",
            )
        })?;

        let entry_count = read_u16(bytes, eocd_pos + 10) as usize;
        let cd_size = read_u32(bytes, eocd_pos + 12) as usize;
        let cd_offset = read_u32(bytes, eocd_pos + 16) as usize;

        if entry_count > limits.max_zip_entries {
            return Err(PackageError::new(
                "deepseek-import/too-large",
                format!("archive has more than {} entries", limits.max_zip_entries),
            ));
        }

        let cd_end = cd_offset.checked_add(cd_size).ok_or_else(|| {
            PackageError::new(
                "deepseek-import/unreadable-archive",
                "central directory offset overflow",
            )
        })?;
        if cd_end > eocd_pos || cd_end > bytes.len() {
            return Err(PackageError::new(
                "deepseek-import/unreadable-archive",
                "central directory extends past archive bounds",
            ));
        }

        let mut entries = BTreeMap::new();
        let mut seen = BTreeSet::new();
        let mut cursor = cd_offset;

        for _ in 0..entry_count {
            if cursor + 46 > cd_end || read_u32(bytes, cursor) != CDH_SIG {
                return Err(PackageError::new(
                    "deepseek-import/unreadable-archive",
                    "corrupt central directory header",
                ));
            }
            let compression = read_u16(bytes, cursor + 10);
            let crc32 = read_u32(bytes, cursor + 16);
            let compressed_size = read_u32(bytes, cursor + 20) as usize;
            let uncompressed_size = read_u32(bytes, cursor + 24) as usize;
            let name_len = read_u16(bytes, cursor + 28) as usize;
            let extra_len = read_u16(bytes, cursor + 30) as usize;
            let comment_len = read_u16(bytes, cursor + 32) as usize;
            let external_attrs = read_u32(bytes, cursor + 38);
            let local_header_offset = read_u32(bytes, cursor + 42) as usize;

            let name_start = cursor + 46;
            let name_end = name_start + name_len;
            let next_cursor = name_end + extra_len + comment_len;
            if next_cursor > cd_end {
                return Err(PackageError::new(
                    "deepseek-import/unreadable-archive",
                    "central directory entry truncated",
                ));
            }

            let name = std::str::from_utf8(&bytes[name_start..name_end]).map_err(|_| {
                PackageError::new(
                    "deepseek-import/unreadable-archive",
                    "entry name is not valid UTF-8",
                )
            })?;

            // Reject symlinks (Unix file type 0o120000 in upper 16 bits of external attributes).
            let unix_mode = (external_attrs >> 16) & 0o170_000;
            if unix_mode == 0o120_000 {
                return Err(PackageError::new(
                    "deepseek-import/unsafe-path",
                    "symbolic links are forbidden in import archives",
                ));
            }

            if !is_safe_entry_path(name) {
                return Err(PackageError::new(
                    "deepseek-import/unsafe-path",
                    "archive contains a path outside the archive root",
                ));
            }

            let normalized = name.replace('\\', "/");
            if !seen.insert(normalized.clone()) {
                return Err(PackageError::new(
                    "deepseek-import/duplicate-entry",
                    "archive contains duplicate entry names",
                ));
            }

            if uncompressed_size > limits.max_entry_bytes {
                return Err(PackageError::new(
                    "deepseek-import/too-large",
                    format!("entry exceeds {} bytes", limits.max_entry_bytes),
                ));
            }

            if !normalized.ends_with('/') {
                entries.insert(
                    normalized,
                    CentralEntry {
                        compression,
                        crc32,
                        compressed_size,
                        uncompressed_size,
                        local_header_offset,
                    },
                );
            }

            cursor = next_cursor;
        }

        Ok(Self {
            bytes,
            entries,
            limits,
            inflated_count: 0,
        })
    }

    pub fn has_entry(&self, name: &str) -> bool {
        self.entries.contains_key(name)
    }

    pub fn entry_names(&self) -> Vec<String> {
        self.entries.keys().cloned().collect()
    }

    pub fn inflated_count(&self) -> usize {
        self.inflated_count
    }

    /// Inflate one validated entry with strict output-byte cap (`max_entry_bytes`)
    /// and CRC32 verification.
    pub fn read_entry(&mut self, name: &str) -> Result<Vec<u8>, PackageError> {
        let Some(entry) = self.entries.get(name).cloned() else {
            return Err(PackageError::new(
                "not_found",
                format!("entry {name} not in archive"),
            ));
        };

        let lfh = entry.local_header_offset;
        if lfh + 30 > self.bytes.len() || read_u32(self.bytes, lfh) != LFH_SIG {
            return Err(PackageError::new(
                "deepseek-import/unreadable-archive",
                "corrupt local file header",
            ));
        }
        let lfh_name_len = read_u16(self.bytes, lfh + 26) as usize;
        let lfh_extra_len = read_u16(self.bytes, lfh + 28) as usize;
        let data_start = lfh + 30 + lfh_name_len + lfh_extra_len;
        let data_end = data_start
            .checked_add(entry.compressed_size)
            .ok_or_else(|| {
                PackageError::new(
                    "deepseek-import/unreadable-archive",
                    "local entry length overflow",
                )
            })?;
        if data_end > self.bytes.len() {
            return Err(PackageError::new(
                "deepseek-import/unreadable-archive",
                "local entry data truncated",
            ));
        }

        let slice = &self.bytes[data_start..data_end];
        let max_bytes = self.limits.max_entry_bytes;

        let out = match entry.compression {
            0 => {
                if slice.len() > max_bytes {
                    return Err(PackageError::new(
                        "deepseek-import/too-large",
                        "entry exceeds maxEntryBytes",
                    ));
                }
                slice.to_vec()
            }
            8 => {
                let mut decoder = DeflateDecoder::new(slice).take((max_bytes + 1) as u64);
                let mut buf = Vec::with_capacity(entry.uncompressed_size.min(max_bytes));
                decoder.read_to_end(&mut buf).map_err(|_| {
                    PackageError::new(
                        "deepseek-import/unreadable-archive",
                        "deflate decompression failed",
                    )
                })?;
                if buf.len() > max_bytes {
                    return Err(PackageError::new(
                        "deepseek-import/too-large",
                        "decompressed entry exceeds maxEntryBytes",
                    ));
                }
                buf
            }
            _ => {
                return Err(PackageError::new(
                    "deepseek-import/unreadable-archive",
                    "unsupported ZIP compression method",
                ));
            }
        };

        let mut crc = Crc::new();
        crc.update(&out);
        if crc.sum() != entry.crc32 {
            return Err(PackageError::new(
                "deepseek-import/unreadable-archive",
                "entry CRC32 mismatch",
            ));
        }

        self.inflated_count += 1;
        Ok(out)
    }
}

fn find_eocd(bytes: &[u8]) -> Option<usize> {
    let min_pos = bytes.len().saturating_sub(22 + 65_535);
    let mut pos = bytes.len() - 22;
    loop {
        if read_u32(bytes, pos) == EOCD_SIG {
            let comment_len = read_u16(bytes, pos + 20) as usize;
            if pos + 22 + comment_len == bytes.len() {
                return Some(pos);
            }
        }
        if pos == min_pos {
            return None;
        }
        pos -= 1;
    }
}

fn read_u16(bytes: &[u8], offset: usize) -> u16 {
    u16::from_le_bytes([bytes[offset], bytes[offset + 1]])
}

fn read_u32(bytes: &[u8], offset: usize) -> u32 {
    u32::from_le_bytes([
        bytes[offset],
        bytes[offset + 1],
        bytes[offset + 2],
        bytes[offset + 3],
    ])
}

/// Build a valid ZIP archive (stored or deflated) for deterministic tests.
pub fn build_zip(entries: &[(&str, &[u8])], deflate: bool) -> Vec<u8> {
    use flate2::Compression;
    use flate2::write::DeflateEncoder;
    use std::io::Write;

    let mut out = Vec::new();
    let mut central = Vec::new();

    for (name, data) in entries {
        let local_offset = out.len() as u32;
        let mut crc = Crc::new();
        crc.update(data);
        let crc_val = crc.sum();

        let (method, payload) = if deflate {
            let mut enc = DeflateEncoder::new(Vec::new(), Compression::default());
            enc.write_all(data).expect("deflate write");
            (8u16, enc.finish().expect("deflate finish"))
        } else {
            (0u16, data.to_vec())
        };

        let name_bytes = name.as_bytes();
        // Local file header.
        out.extend_from_slice(&LFH_SIG.to_le_bytes());
        out.extend_from_slice(&20u16.to_le_bytes()); // version needed
        out.extend_from_slice(&0u16.to_le_bytes()); // flags
        out.extend_from_slice(&method.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes()); // mod time
        out.extend_from_slice(&0u16.to_le_bytes()); // mod date
        out.extend_from_slice(&crc_val.to_le_bytes());
        out.extend_from_slice(&(payload.len() as u32).to_le_bytes());
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(&(name_bytes.len() as u16).to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes()); // extra len
        out.extend_from_slice(name_bytes);
        out.extend_from_slice(&payload);

        // Central directory header.
        central.extend_from_slice(&CDH_SIG.to_le_bytes());
        central.extend_from_slice(&20u16.to_le_bytes()); // version made by
        central.extend_from_slice(&20u16.to_le_bytes()); // version needed
        central.extend_from_slice(&0u16.to_le_bytes()); // flags
        central.extend_from_slice(&method.to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes()); // mod time
        central.extend_from_slice(&0u16.to_le_bytes()); // mod date
        central.extend_from_slice(&crc_val.to_le_bytes());
        central.extend_from_slice(&(payload.len() as u32).to_le_bytes());
        central.extend_from_slice(&(data.len() as u32).to_le_bytes());
        central.extend_from_slice(&(name_bytes.len() as u16).to_le_bytes());
        central.extend_from_slice(&0u16.to_le_bytes()); // extra
        central.extend_from_slice(&0u16.to_le_bytes()); // comment
        central.extend_from_slice(&0u16.to_le_bytes()); // disk
        central.extend_from_slice(&0u16.to_le_bytes()); // internal attrs
        central.extend_from_slice(&0u32.to_le_bytes()); // external attrs
        central.extend_from_slice(&local_offset.to_le_bytes());
        central.extend_from_slice(name_bytes);
    }

    let cd_offset = out.len() as u32;
    let cd_size = central.len() as u32;
    out.extend_from_slice(&central);

    // EOCD.
    out.extend_from_slice(&EOCD_SIG.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());
    out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    out.extend_from_slice(&(entries.len() as u16).to_le_bytes());
    out.extend_from_slice(&cd_size.to_le_bytes());
    out.extend_from_slice(&cd_offset.to_le_bytes());
    out.extend_from_slice(&0u16.to_le_bytes());

    out
}
