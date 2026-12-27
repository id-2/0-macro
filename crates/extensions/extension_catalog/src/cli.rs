//! Curator CLI, reached as `cargo x extensions <command>`.
//!
//! Commands: `pack`, `check`, `sign`, `publish`, `revoke`, `verify`, and for the production key
//! `keygen`, `renew`, `expiry` (`cli/renewal.rs`). `test-catalog` writes a local catalog of the
//! test bundle (`cli/test_catalog.rs`). Every finding is one
//! line on stderr, `<code>: <message>`. When several findings exist the command reports all of
//! them and exits with the lowest non-zero code of their classes. No command reads a private key
//! from the repository, and a command that fails writes nothing.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use chrono::{DateTime, SubsecRound, TimeDelta, Utc};
use clap::{Parser, Subcommand, ValueEnum};

use crate::archive::{ArchiveLimits, SourceFile};
use crate::canonical::{from_json, to_canonical_json};
use crate::digest::Sha256Hex;
use crate::error::{CatalogError, TrustFailure};
use crate::manifest_facts::ManifestFacts;
use crate::model::{
    Advisory, Decision, Index, KeyStatus, PackageListing, ReleaseRecord, Revocation,
    RevocationAction, RevocationList, RevocationReason, SignatureContext, SignatureEnvelope,
    TrustDomain, TrustRoot, TrustRoots,
};
use crate::publish::{self, CatalogIdentity, PreviousDocument, PublishInput, Validity};
use crate::release::{self, PackedRelease};
use crate::signature::{CatalogSigningKey, TrustAnchor, ensure_outside_repository};
use crate::verify::{self, PreviousIndex, VerifyContext, find_release};

mod renewal;
mod test_catalog;

/// `cargo x extensions`.
#[derive(Debug, Parser)]
#[command(
    name = "cargo x extensions",
    about = "Pack, check, sign, publish, revoke and verify Rox catalog releases"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Build `release.json` from the package files; write the archive to `--out` when given.
    Pack {
        /// Package IDs, for example `rox.team-tasks`.
        #[arg(required_unless_present = "all")]
        ids: Vec<String>,
        /// Every package under `apps/web/src/extensions/`.
        #[arg(long, conflicts_with = "ids")]
        all: bool,
        /// Directory for `<id>-<version>.roxpkg`. Must be outside the repository.
        #[arg(long)]
        out: Option<PathBuf>,
    },
    /// Rebuild releases in memory and compare them with the committed records, listings and
    /// index (the CI gate).
    Check {
        /// Package IDs.
        #[arg(required_unless_present = "all")]
        ids: Vec<String>,
        /// Every package with sources or a committed record.
        #[arg(long, conflicts_with = "ids")]
        all: bool,
    },
    /// Write the detached envelope of `index.json` or `revocations.json`.
    Sign {
        /// Which document to sign.
        #[arg(long, value_enum)]
        document: DocumentArg,
        /// Key file outside the repository.
        #[arg(
            long,
            required_unless_present = "ephemeral_test_key",
            conflicts_with = "ephemeral_test_key"
        )]
        signing_key_file: Option<PathBuf>,
        /// Generate a `test` key in this directory (outside the repository) and sign with it.
        /// The directory receives `signing-key.json` and `trust-root.json` for the build.
        #[arg(long)]
        ephemeral_test_key: Option<PathBuf>,
    },
    /// Admit committed releases into `index.json`.
    Publish {
        /// Releases as `<id>@<version>`.
        #[arg(required_unless_present = "all")]
        releases: Vec<String>,
        /// Every committed `release.json`.
        #[arg(long, conflicts_with = "releases")]
        all: bool,
        /// Curator role, never a personal name.
        #[arg(long)]
        curator: String,
        /// SHA-256 of the evidence file of these releases.
        #[arg(long)]
        evidence_sha256: String,
        /// Catalog ID for the first index.
        #[arg(long, default_value = "rox")]
        catalog_id: String,
        /// Trust domain for the first index.
        #[arg(long, value_enum, default_value = "test")]
        trust_domain: DomainArg,
        /// Days until `expiresAt`.
        #[arg(long, default_value_t = 30)]
        valid_days: i64,
        /// Time to stamp, RFC 3339. Defaults to the clock.
        #[arg(long)]
        now: Option<String>,
    },
    /// Revoke one published release in the index and the revocation list.
    Revoke {
        /// Package ID.
        id: String,
        /// Version.
        version: String,
        /// Reason code.
        #[arg(long, value_enum)]
        reason: ReasonArg,
        /// Host action.
        #[arg(long, value_enum)]
        action: ActionArg,
        /// Version offered as the fix.
        #[arg(long)]
        fixed_in: Option<String>,
        /// English advisory.
        #[arg(long)]
        advisory_en: String,
        /// Russian advisory.
        #[arg(long)]
        advisory_ru: String,
        /// Days until the index expires.
        #[arg(long, default_value_t = 30)]
        index_valid_days: i64,
        /// Days until the revocation list expires.
        #[arg(long, default_value_t = 7)]
        revocations_valid_days: i64,
        /// Time to stamp, RFC 3339.
        #[arg(long)]
        now: Option<String>,
    },
    /// Verify the signed index and revocation list as a client would.
    Verify {
        /// Trust roots file. Defaults to `extensions/trust/roots.json`.
        #[arg(long)]
        roots: Option<PathBuf>,
        /// A `trust-root.json` written by `sign --ephemeral-test-key`.
        #[arg(long)]
        test_trust_root: Option<PathBuf>,
        /// Accepted trust domains. Defaults to `production`.
        #[arg(long, value_enum)]
        accept: Vec<DomainArg>,
        /// Lowest acceptable index sequence.
        #[arg(long, default_value_t = 1)]
        min_sequence: u64,
        /// Last verified index, for the hash chain and history rules.
        #[arg(long)]
        previous: Option<PathBuf>,
        /// Time to check against, RFC 3339.
        #[arg(long)]
        now: Option<String>,
    },
    /// Create a `production` or `staging` signing key. The key file goes to `--out` outside the
    /// repository; the public half is added to `extensions/trust/roots.json`.
    Keygen {
        /// Domain of the new key.
        #[arg(long, value_enum)]
        trust_domain: DomainArg,
        /// Key file to create, outside the repository. An existing file is never replaced.
        #[arg(long)]
        out: PathBuf,
        /// Catalog the key signs.
        #[arg(long, default_value = "rox")]
        catalog_id: String,
        /// Start of the key's validity, RFC 3339. Defaults to the clock.
        #[arg(long)]
        now: Option<String>,
    },
    /// Stamp `index.json` and `revocations.json` again with a new validity period and sign both.
    Renew {
        /// Key file outside the repository. A `test` catalog renewed with a `production` key
        /// moves to `production`.
        #[arg(long)]
        signing_key_file: PathBuf,
        /// Renew only when a document expires within this many days; otherwise change nothing.
        #[arg(long)]
        if_within_days: Option<i64>,
        /// Days until the index expires.
        #[arg(long, default_value_t = 30)]
        index_valid_days: i64,
        /// Days until the revocation list expires.
        #[arg(long, default_value_t = 7)]
        revocations_valid_days: i64,
        /// Time to stamp, RFC 3339.
        #[arg(long)]
        now: Option<String>,
    },
    /// Fail when `index.json` or `revocations.json` expires within `--within-days`.
    Expiry {
        /// Margin in days.
        #[arg(long, default_value_t = 3)]
        within_days: i64,
        /// Time to check against, RFC 3339.
        #[arg(long)]
        now: Option<String>,
    },
    /// Write a catalog of the test bundle, signed with a fresh `test` key, for a local stack.
    TestCatalog {
        /// Directory for the catalog. Must be outside the repository.
        #[arg(long)]
        out: PathBuf,
        /// Time to stamp, RFC 3339. Defaults to the clock.
        #[arg(long)]
        now: Option<String>,
    },
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum DocumentArg {
    Index,
    Revocations,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
enum DomainArg {
    Production,
    Staging,
    Test,
}

impl From<DomainArg> for TrustDomain {
    fn from(value: DomainArg) -> Self {
        match value {
            DomainArg::Production => Self::Production,
            DomainArg::Staging => Self::Staging,
            DomainArg::Test => Self::Test,
        }
    }
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum ReasonArg {
    Security,
    DataLoss,
    License,
    Malfunction,
    PublisherRequest,
    Policy,
}

impl From<ReasonArg> for RevocationReason {
    fn from(value: ReasonArg) -> Self {
        match value {
            ReasonArg::Security => Self::Security,
            ReasonArg::DataLoss => Self::DataLoss,
            ReasonArg::License => Self::License,
            ReasonArg::Malfunction => Self::Malfunction,
            ReasonArg::PublisherRequest => Self::PublisherRequest,
            ReasonArg::Policy => Self::Policy,
        }
    }
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum ActionArg {
    BlockInstall,
    DisableOnLaunch,
    DisableNow,
}

impl From<ActionArg> for RevocationAction {
    fn from(value: ActionArg) -> Self {
        match value {
            ActionArg::BlockInstall => Self::BlockInstall,
            ActionArg::DisableOnLaunch => Self::DisableOnLaunch,
            ActionArg::DisableNow => Self::DisableNow,
        }
    }
}

/// Parses `args` (without the program name) and runs one command against the repository at
/// `repository_root`.
pub fn run(repository_root: &Path, args: Vec<String>) -> ExitCode {
    let cli =
        match Cli::try_parse_from(std::iter::once("cargo x extensions".to_owned()).chain(args)) {
            Ok(cli) => cli,
            Err(err) => {
                // clap prints help and usage errors itself; exit 0 for --help, 2 for errors.
                let _ = err.print();
                return ExitCode::from(if err.use_stderr() { 2 } else { 0 });
            }
        };

    let layout = Layout {
        root: repository_root.to_path_buf(),
    };

    let findings = match execute(&layout, cli.command) {
        Ok(findings) => findings,
        Err(err) => vec![err],
    };

    for finding in &findings {
        eprintln!("{}: {}", finding.code(), finding_text(finding));
    }

    match verify::lowest_exit_code(findings) {
        Some(first) => ExitCode::from(first.exit_code()),
        None => ExitCode::SUCCESS,
    }
}

// The Display text starts with the code already; strip it so each line names the code once.
fn finding_text(finding: &CatalogError) -> String {
    let text = finding.to_string();
    let prefix = format!("{}: ", finding.code());
    text.strip_prefix(&prefix)
        .map(str::to_owned)
        .unwrap_or(text)
}

fn execute(layout: &Layout, command: Command) -> Result<Vec<CatalogError>, CatalogError> {
    match command {
        Command::Pack { ids, all, out } => {
            pack(layout, &package_ids(layout, ids, all)?, out.as_deref())
        }
        Command::Check { ids, all } => check(layout, &package_ids(layout, ids, all)?),
        Command::Sign {
            document,
            signing_key_file,
            ephemeral_test_key,
        } => sign(
            layout,
            document,
            signing_key_file.as_deref(),
            ephemeral_test_key.as_deref(),
        ),
        Command::Publish {
            releases,
            all,
            curator,
            evidence_sha256,
            catalog_id,
            trust_domain,
            valid_days,
            now,
        } => {
            let releases = if all {
                committed_releases(layout)?
            } else {
                parse_release_refs(&releases)?
            };
            let request = PublishRequest {
                curator,
                evidence_sha256: Sha256Hex::try_from(evidence_sha256)?,
                identity: CatalogIdentity {
                    catalog_id,
                    trust_domain: trust_domain.into(),
                },
                validity: TimeDelta::days(valid_days),
                now: parse_now(now)?,
            };
            publish_releases(layout, &releases, request)
        }
        Command::Revoke {
            id,
            version,
            reason,
            action,
            fixed_in,
            advisory_en,
            advisory_ru,
            index_valid_days,
            revocations_valid_days,
            now,
        } => {
            let now = parse_now(now)?;
            let revocation = Revocation {
                reason: reason.into(),
                action: action.into(),
                revoked_at: now,
                fixed_in,
                advisory: Advisory {
                    en: advisory_en,
                    ru: advisory_ru,
                },
            };
            let validity = Validity {
                index: TimeDelta::days(index_valid_days),
                revocations: TimeDelta::days(revocations_valid_days),
            };
            revoke(layout, &id, &version, revocation, now, validity)
        }
        Command::Verify {
            roots,
            test_trust_root,
            accept,
            min_sequence,
            previous,
            now,
        } => {
            let accepted: Vec<TrustDomain> = if accept.is_empty() {
                vec![TrustDomain::Production]
            } else {
                accept.into_iter().map(TrustDomain::from).collect()
            };
            let roots = roots.unwrap_or_else(|| layout.roots());
            verify_documents(
                layout,
                &roots,
                test_trust_root.as_deref(),
                &accepted,
                min_sequence,
                previous.as_deref(),
                parse_now(now)?,
            )
        }
        Command::Keygen {
            trust_domain,
            out,
            catalog_id,
            now,
        } => renewal::keygen(
            layout,
            trust_domain.into(),
            &out,
            &catalog_id,
            parse_now(now)?,
        ),
        Command::Renew {
            signing_key_file,
            if_within_days,
            index_valid_days,
            revocations_valid_days,
            now,
        } => renewal::renew(
            layout,
            &signing_key_file,
            if_within_days.map(TimeDelta::days),
            Validity {
                index: TimeDelta::days(index_valid_days),
                revocations: TimeDelta::days(revocations_valid_days),
            },
            parse_now(now)?,
        ),
        Command::Expiry { within_days, now } => {
            renewal::expiry(layout, TimeDelta::days(within_days), parse_now(now)?)
        }
        Command::TestCatalog { out, now } => test_catalog::write(layout, &out, parse_now(now)?),
    }
}

// ---------------------------------------------------------------------------------------------
// Repository layout

struct Layout {
    root: PathBuf,
}

impl Layout {
    fn extensions(&self) -> PathBuf {
        self.root.join("extensions")
    }

    fn release_record(&self, id: &str, version: &str) -> PathBuf {
        self.extensions()
            .join("releases")
            .join(id)
            .join(version)
            .join("release.json")
    }

    fn listing(&self, id: &str) -> PathBuf {
        self.extensions()
            .join("catalog")
            .join("listings")
            .join(format!("{id}.json"))
    }

    fn document(&self, document: DocumentArg) -> PathBuf {
        let name = match document {
            DocumentArg::Index => "index.json",
            DocumentArg::Revocations => "revocations.json",
        };
        self.extensions().join("index").join(name)
    }

    fn signature(&self, document: DocumentArg) -> PathBuf {
        let mut path = self.document(document).into_os_string();
        path.push(".sig");
        PathBuf::from(path)
    }

    fn roots(&self) -> PathBuf {
        self.extensions().join("trust").join("roots.json")
    }

    fn web_sources(&self) -> PathBuf {
        self.root.join("apps/web/src/extensions")
    }

    // Bot templates are data, so they live outside the web client.
    fn bot_sources(&self) -> PathBuf {
        self.extensions().join("catalog").join("bots")
    }

    fn package_source(&self, id: &str) -> PathBuf {
        let template = self.bot_sources().join(id);
        if template.join("rox-extension.json").is_file() {
            template
        } else {
            self.web_sources().join(id)
        }
    }

    fn manifest(&self, id: &str) -> PathBuf {
        self.package_source(id).join("rox-extension.json")
    }

    fn previous_dir(&self, id: &str) -> PathBuf {
        self.package_source(id).join("previous")
    }

    fn previous_manifest(&self, id: &str) -> PathBuf {
        self.previous_dir(id).join("rox-extension.json")
    }

    fn server_sources(&self, module: &str) -> PathBuf {
        self.root.join("crates/extension_packages/src").join(module)
    }

    fn find_locale_file(&self, locale: &str, namespace: &str) -> Option<(PathBuf, String)> {
        let kebab = camel_to_kebab(namespace);
        let candidates = [
            (
                self.root
                    .join("apps/web/src/lib/i18n/locales")
                    .join(locale)
                    .join(format!("{namespace}.ts")),
                format!("locale/{locale}/{namespace}.ts"),
            ),
            (
                self.root
                    .join("apps/web/src/lib/i18n/locales")
                    .join(locale)
                    .join(format!("{kebab}.ts")),
                format!("locale/{locale}/{kebab}.ts"),
            ),
            (
                self.extensions()
                    .join("locales")
                    .join(locale)
                    .join(format!("{kebab}.json")),
                format!("locale/{locale}/{kebab}.json"),
            ),
            (
                self.extensions()
                    .join("locales")
                    .join(locale)
                    .join(format!("{namespace}.json")),
                format!("locale/{locale}/{namespace}.json"),
            ),
        ];
        candidates.into_iter().find(|(path, _)| path.is_file())
    }
}

fn camel_to_kebab(name: &str) -> String {
    let mut out = String::with_capacity(name.len() + 4);
    let mut prev_lower_or_digit = false;
    for ch in name.chars() {
        if ch.is_ascii_uppercase() {
            if prev_lower_or_digit {
                out.push('-');
            }
            out.push(ch.to_ascii_lowercase());
            prev_lower_or_digit = false;
        } else {
            out.push(ch);
            prev_lower_or_digit = ch.is_ascii_lowercase() || ch.is_ascii_digit();
        }
    }
    out
}

fn read(path: &Path) -> Result<Vec<u8>, CatalogError> {
    fs::read(path).map_err(|err| CatalogError::Internal(format!("{}: {err}", path.display())))
}

fn read_optional(path: &Path) -> Result<Option<Vec<u8>>, CatalogError> {
    match fs::read(path) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(err) => Err(CatalogError::Internal(format!("{}: {err}", path.display()))),
    }
}

// Writes only when the bytes differ, so a repeated run changes no file.
fn write_if_changed(path: &Path, bytes: &[u8]) -> Result<bool, CatalogError> {
    if read_optional(path)?.as_deref() == Some(bytes) {
        return Ok(false);
    }

    let io_error =
        |err: std::io::Error| CatalogError::Internal(format!("{}: {err}", path.display()));
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(io_error)?;
    }
    fs::write(path, bytes).map_err(io_error)?;

    Ok(true)
}

fn parse_now(now: Option<String>) -> Result<DateTime<Utc>, CatalogError> {
    match now {
        None => Ok(Utc::now().trunc_subsecs(0)),
        Some(text) => DateTime::parse_from_rfc3339(&text)
            .map(|time| time.with_timezone(&Utc).trunc_subsecs(0))
            .map_err(|err| CatalogError::Usage(format!("--now `{text}`: {err}"))),
    }
}

fn package_ids(layout: &Layout, ids: Vec<String>, all: bool) -> Result<Vec<String>, CatalogError> {
    if !all {
        return Ok(ids);
    }

    let mut found = Vec::new();
    for sources in [layout.web_sources(), layout.bot_sources()] {
        for item in fs::read_dir(sources).into_iter().flatten().flatten() {
            let name = item.file_name().to_string_lossy().into_owned();
            if layout.manifest(&name).is_file() {
                found.push(name);
            }
        }
    }

    for (id, _) in committed_releases(layout)? {
        found.push(id);
    }

    found.sort();
    found.dedup();
    Ok(found)
}

fn committed_releases(layout: &Layout) -> Result<Vec<(String, String)>, CatalogError> {
    let mut releases = Vec::new();
    let Ok(packages) = fs::read_dir(layout.extensions().join("releases")) else {
        return Ok(releases);
    };

    for package in packages.flatten() {
        let id = package.file_name().to_string_lossy().into_owned();
        for version in fs::read_dir(package.path()).into_iter().flatten().flatten() {
            let version = version.file_name().to_string_lossy().into_owned();
            if layout.release_record(&id, &version).is_file() {
                releases.push((id.clone(), version));
            }
        }
    }

    releases.sort();
    Ok(releases)
}

fn parse_release_refs(refs: &[String]) -> Result<Vec<(String, String)>, CatalogError> {
    refs.iter()
        .map(|text| {
            text.split_once('@')
                .map(|(id, version)| (id.to_owned(), version.to_owned()))
                .ok_or_else(|| CatalogError::Usage(format!("`{text}` is not <id>@<version>")))
        })
        .collect()
}

// ---------------------------------------------------------------------------------------------
// pack and check

// Reads the manifest facts and every file the content hash covers: the web directory, the
// server module directory and one message file per supported locale.
fn build_release(
    layout: &Layout,
    id: &str,
) -> Result<(ManifestFacts, PackedRelease), CatalogError> {
    build_release_from_web_dir(layout, id, &layout.package_source(id), true)
}

fn build_release_from_web_dir(
    layout: &Layout,
    id: &str,
    web_dir: &Path,
    skip_previous: bool,
) -> Result<(ManifestFacts, PackedRelease), CatalogError> {
    let manifest_path = web_dir.join("rox-extension.json");
    let manifest = ManifestFacts::parse_validated(&read(&manifest_path)?)?;
    if manifest.id != id {
        return Err(CatalogError::IdentityConflict(format!(
            "{} declares `{}`",
            manifest_path.display(),
            manifest.id
        )));
    }

    if manifest.bot_template.is_some() != web_dir.starts_with(layout.bot_sources()) {
        return Err(CatalogError::SchemaInvalid(format!(
            "{id}: a bot template, and nothing else, lives in extensions/catalog/bots"
        )));
    }

    let mut files = release::collect_tree("web", web_dir)?;
    if skip_previous {
        files.retain(|file| !file.entry.path.starts_with("web/previous/"));
    }

    let server = layout.server_sources(&manifest.server_module_name());
    if server.is_dir() {
        files.extend(release::collect_tree("server", &server)?);
    }

    for locale in &manifest.locales.supported {
        let Some((path, release_path)) =
            layout.find_locale_file(locale, &manifest.locales.namespace)
        else {
            return Err(CatalogError::SchemaInvalid(format!(
                "{id}: message file for locale `{locale}` namespace `{}` is missing",
                manifest.locales.namespace
            )));
        };
        let bytes = read(&path)?;
        files.push(SourceFile::new(release_path, bytes));
    }

    let packed = release::pack_release(&manifest, files, &ArchiveLimits::default())?;
    Ok((manifest, packed))
}

fn pack(
    layout: &Layout,
    ids: &[String],
    out: Option<&Path>,
) -> Result<Vec<CatalogError>, CatalogError> {
    if let Some(out) = out {
        ensure_outside_repository(out, &layout.root)
            .map_err(|_| CatalogError::Usage("--out must be outside the repository".to_owned()))?;
    }

    let mut findings = Vec::new();

    for id in ids {
        let mut sources = Vec::new();
        if layout.previous_manifest(id).is_file() {
            let skip_packed_previous = read_optional(&layout.previous_manifest(id))?
                .and_then(|bytes| ManifestFacts::parse(&bytes).ok())
                .and_then(|prev_manifest| {
                    read_optional(&layout.release_record(id, &prev_manifest.version))
                        .ok()
                        .flatten()
                })
                .and_then(|bytes| from_json::<ReleaseRecord>(&bytes, "release.json").ok())
                .is_some_and(|record| !record.content_hash.is_placeholder());
            if !skip_packed_previous {
                sources.push((layout.previous_dir(id), false));
            }
        }
        sources.push((layout.package_source(id), true));

        for (web_dir, skip_previous) in sources {
            let (manifest, packed) =
                match build_release_from_web_dir(layout, id, &web_dir, skip_previous) {
                    Ok(built) => built,
                    Err(err) => {
                        findings.push(err);
                        continue;
                    }
                };

            let record_path = layout.release_record(&manifest.id, &manifest.version);
            if let Some(bytes) = read_optional(&record_path)? {
                let committed: ReleaseRecord = from_json(&bytes, "release.json")?;
                let replaceable = committed.content_hash.is_placeholder()
                    || committed.content_hash == packed.record.content_hash;
                if !replaceable {
                    findings.push(CatalogError::ImmutabilityViolation(format!(
                        "{id}@{}: sources changed after the release was packed; raise the version",
                        manifest.version
                    )));
                    continue;
                }
            }

            if write_if_changed(&record_path, &to_canonical_json(&packed.record)?)? {
                eprintln!(
                    "packed {id}@{} {}",
                    manifest.version, packed.record.content_hash
                );
            }

            if let Some(out) = out {
                let archive_path = out.join(format!("{id}-{}.roxpkg", manifest.version));
                write_if_changed(&archive_path, &packed.archive)?;
            }
        }
    }

    Ok(findings)
}

fn check(layout: &Layout, ids: &[String]) -> Result<Vec<CatalogError>, CatalogError> {
    let mut findings = Vec::new();

    let index = match read_optional(&layout.document(DocumentArg::Index))? {
        Some(bytes) => {
            let index: Index = from_json(&bytes, "index.json")?;
            findings.extend(verify::check_index_structure(&index));
            Some(index)
        }
        None => None,
    };

    for id in ids {
        findings.extend(check_package(layout, id, index.as_ref())?);
    }

    Ok(findings)
}

fn check_package(
    layout: &Layout,
    id: &str,
    index: Option<&Index>,
) -> Result<Vec<CatalogError>, CatalogError> {
    let mut findings = Vec::new();

    if !layout.manifest(id).is_file() {
        findings.push(CatalogError::GeneratedStale(format!(
            "{id}: release.json exists but its rox-extension.json does not"
        )));
        return Ok(findings);
    }

    let (manifest, packed) = build_release(layout, id)?;
    let label = format!("{id}@{}", manifest.version);

    // A second build must give the same archive bytes; otherwise CI cannot compare.
    let (_, second) = build_release(layout, id)?;
    if second.archive != packed.archive {
        findings.push(CatalogError::IntegrityFailed(format!(
            "{label}: build is not reproducible"
        )));
    }

    let record_path = layout.release_record(id, &manifest.version);
    let Some(committed_bytes) = read_optional(&record_path)? else {
        findings.push(CatalogError::GeneratedStale(format!(
            "{label}: release.json is missing; run `cargo x extensions pack {id}`"
        )));
        return Ok(findings);
    };

    let committed: ReleaseRecord = from_json(&committed_bytes, "release.json")?;
    findings.extend(release::check_record_against_manifest(
        &committed, &manifest,
    ));

    let placeholder = committed.content_hash.is_placeholder();
    if !placeholder && committed.content_hash != packed.record.content_hash {
        findings.push(CatalogError::ImmutabilityViolation(format!(
            "{label}: sources differ from the packed release; raise the version"
        )));
    } else if !placeholder && committed_bytes != to_canonical_json(&packed.record)? {
        findings.push(CatalogError::GeneratedStale(format!(
            "{label}: release.json differs from a fresh pack; run `cargo x extensions pack {id}`"
        )));
    }

    if !placeholder
        && let Err(err) = release::check_archive_against_record(
            &packed.archive,
            &committed,
            &ArchiveLimits::default(),
        )
    {
        findings.push(err);
    }

    match read_optional(&layout.listing(id))? {
        Some(bytes) => {
            let listing: PackageListing = from_json(&bytes, "listing")?;
            findings.extend(release::check_listing_against_manifest(&listing, &manifest));
        }
        None => findings.push(CatalogError::SchemaInvalid(format!(
            "{id}: extensions/catalog/listings/{id}.json is missing"
        ))),
    }

    if let Some(entry) = index.and_then(|index| find_release(index, id, &manifest.version)) {
        if entry.content_hash.is_placeholder() {
            findings.push(CatalogError::IntegrityFailed(format!(
                "{label}: the index entry holds the placeholder hash; run `cargo x extensions publish {label}`"
            )));
        } else {
            findings.extend(release::check_index_entry_against_record(entry, &committed));
        }
    }

    Ok(findings)
}

// ---------------------------------------------------------------------------------------------
// publish and revoke

struct PublishRequest {
    curator: String,
    evidence_sha256: Sha256Hex,
    identity: CatalogIdentity,
    validity: TimeDelta,
    now: DateTime<Utc>,
}

fn publish_releases(
    layout: &Layout,
    releases: &[(String, String)],
    request: PublishRequest,
) -> Result<Vec<CatalogError>, CatalogError> {
    let mut records = Vec::new();
    let mut listings = Vec::new();

    for (id, version) in releases {
        let path = layout.release_record(id, version);
        if path.starts_with(layout.extensions().join("testdata")) {
            return Err(CatalogError::Usage(
                "publish never reads extensions/testdata".to_owned(),
            ));
        }
        records.push(from_json::<ReleaseRecord>(&read(&path)?, "release.json")?);
        listings.push(from_json::<PackageListing>(
            &read(&layout.listing(id))?,
            "listing",
        )?);
    }

    let decision = Decision {
        curator: request.curator,
        decided_at: request.now,
        evidence_sha256: request.evidence_sha256,
    };
    let inputs: Vec<PublishInput<'_>> = records
        .iter()
        .zip(&listings)
        .map(|(record, listing)| PublishInput {
            record,
            listing,
            decision: decision.clone(),
        })
        .collect();

    let previous_bytes = read_optional(&layout.document(DocumentArg::Index))?;
    let previous_index: Option<Index> = previous_bytes
        .as_deref()
        .map(|bytes| from_json(bytes, "index.json"))
        .transpose()?;
    let previous = previous_bytes
        .as_deref()
        .zip(previous_index.as_ref())
        .map(|(bytes, document)| PreviousDocument { bytes, document });

    let outcome = match publish::publish(
        previous,
        &request.identity,
        &inputs,
        request.now,
        request.validity,
    ) {
        Ok(outcome) => outcome,
        Err(findings) => return Ok(findings),
    };

    if outcome.changed {
        write_if_changed(
            &layout.document(DocumentArg::Index),
            &to_canonical_json(&outcome.index)?,
        )?;
        eprintln!(
            "index sequence {}; sign it with `cargo x extensions sign --document index`",
            outcome.index.sequence
        );
    }

    // A catalog always has both documents.
    let revocations_path = layout.document(DocumentArg::Revocations);
    if read_optional(&revocations_path)?.is_none() {
        let identity = CatalogIdentity {
            catalog_id: outcome.index.catalog_id.clone(),
            trust_domain: outcome.index.trust_domain,
        };
        let list = publish::empty_revocations(&identity, request.now, TimeDelta::days(7));
        write_if_changed(&revocations_path, &to_canonical_json(&list)?)?;
    }

    Ok(Vec::new())
}

fn revoke(
    layout: &Layout,
    id: &str,
    version: &str,
    revocation: Revocation,
    now: DateTime<Utc>,
    validity: Validity,
) -> Result<Vec<CatalogError>, CatalogError> {
    let index_bytes = read(&layout.document(DocumentArg::Index))?;
    let index: Index = from_json(&index_bytes, "index.json")?;
    let list: RevocationList = from_json(
        &read(&layout.document(DocumentArg::Revocations))?,
        "revocations.json",
    )?;

    let previous = PreviousDocument {
        bytes: &index_bytes,
        document: &index,
    };

    match publish::revoke(previous, &list, id, version, revocation, now, validity) {
        Ok((next_index, next_list)) => {
            // Both documents are built and checked before either is written.
            let index_out = to_canonical_json(&next_index)?;
            let list_out = to_canonical_json(&next_list)?;
            write_if_changed(&layout.document(DocumentArg::Index), &index_out)?;
            write_if_changed(&layout.document(DocumentArg::Revocations), &list_out)?;
            eprintln!("revoked {id}@{version}; sign both documents again");
            Ok(Vec::new())
        }
        Err(findings) => Ok(findings),
    }
}

// ---------------------------------------------------------------------------------------------
// sign and verify

struct DocumentHeader {
    catalog_id: String,
    trust_domain: TrustDomain,
    sequence: u64,
}

fn document_header(document: DocumentArg, bytes: &[u8]) -> Result<DocumentHeader, CatalogError> {
    match document {
        DocumentArg::Index => {
            let index: Index = from_json(bytes, "index.json")?;
            Ok(DocumentHeader {
                catalog_id: index.catalog_id,
                trust_domain: index.trust_domain,
                sequence: index.sequence,
            })
        }
        DocumentArg::Revocations => {
            let list: RevocationList = from_json(bytes, "revocations.json")?;
            Ok(DocumentHeader {
                catalog_id: list.catalog_id,
                trust_domain: list.trust_domain,
                sequence: list.sequence,
            })
        }
    }
}

fn context_of(document: DocumentArg) -> SignatureContext {
    match document {
        DocumentArg::Index => SignatureContext::Index,
        DocumentArg::Revocations => SignatureContext::Revocations,
    }
}

fn sign(
    layout: &Layout,
    document: DocumentArg,
    signing_key_file: Option<&Path>,
    ephemeral_test_key: Option<&Path>,
) -> Result<Vec<CatalogError>, CatalogError> {
    let bytes = read(&layout.document(document))?;
    let header = document_header(document, &bytes)?;

    let key = match (signing_key_file, ephemeral_test_key) {
        (Some(path), _) => CatalogSigningKey::read_key_file(path, &layout.root)?,
        (None, Some(dir)) => {
            ensure_outside_repository(dir, &layout.root)?;
            let key = CatalogSigningKey::generate_test();
            fs::create_dir_all(dir)
                .map_err(|err| CatalogError::Internal(format!("{}: {err}", dir.display())))?;
            key.write_key_file(&dir.join("signing-key.json"), &layout.root)?;
            let root = key.trust_root(
                &header.catalog_id,
                Utc::now().trunc_subsecs(0) - TimeDelta::days(1),
            );
            write_if_changed(&dir.join("trust-root.json"), &to_canonical_json(&root)?)?;
            key
        }
        (None, None) => {
            return Err(CatalogError::Usage(
                "give --signing-key-file or --ephemeral-test-key".to_owned(),
            ));
        }
    };

    if key.trust_domain() != header.trust_domain {
        return Err(CatalogError::TrustFailed(TrustFailure::WrongDomain {
            found: key.trust_domain().as_str().to_owned(),
        }));
    }

    ensure_listed(layout, &key, &header.catalog_id)?;

    let envelope = key.sign(
        context_of(document),
        &header.catalog_id,
        header.sequence,
        &bytes,
    );
    write_if_changed(&layout.signature(document), &to_canonical_json(&envelope)?)?;

    Ok(Vec::new())
}

// A production or staging key must be an active root of this catalog before it signs.
fn ensure_listed(
    layout: &Layout,
    key: &CatalogSigningKey,
    catalog_id: &str,
) -> Result<(), CatalogError> {
    if key.trust_domain() == TrustDomain::Test {
        return Ok(());
    }

    let roots: TrustRoots = from_json(&read(&layout.roots())?, "roots.json")?;
    let listed = roots.keys.iter().any(|root| {
        root.key_id == key.key_id()
            && root.catalog_id == catalog_id
            && root.status == KeyStatus::Active
    });
    if listed {
        Ok(())
    } else {
        Err(CatalogError::TrustFailed(TrustFailure::UnknownKey))
    }
}

fn verify_documents(
    layout: &Layout,
    roots_path: &Path,
    test_trust_root: Option<&Path>,
    accepted: &[TrustDomain],
    min_sequence: u64,
    previous_path: Option<&Path>,
    now: DateTime<Utc>,
) -> Result<Vec<CatalogError>, CatalogError> {
    let mut anchors = match read_optional(roots_path)? {
        Some(bytes) => TrustAnchor::from_roots_file(from_json(&bytes, "roots.json")?)?,
        None => Vec::new(),
    };

    if let Some(path) = test_trust_root {
        let root: TrustRoot = from_json(&read(path)?, "trust-root.json")?;
        anchors.push(TrustAnchor::from_root(root)?);
    }

    let previous_bytes = previous_path.map(read).transpose()?;
    let previous_index: Option<Index> = previous_bytes
        .as_deref()
        .map(|bytes| from_json(bytes, "previous index"))
        .transpose()?;

    let context = VerifyContext {
        anchors: &anchors,
        accepted_domains: accepted,
        now,
        min_sequence,
        previous: previous_bytes
            .as_deref()
            .zip(previous_index.as_ref())
            .map(|(bytes, index)| PreviousIndex { bytes, index }),
    };

    let index_bytes = read(&layout.document(DocumentArg::Index))?;
    let index_envelope: SignatureEnvelope = from_json(
        &read(&layout.signature(DocumentArg::Index))?,
        "index.json.sig",
    )?;
    let index = verify::verify_signed_index(&index_bytes, &index_envelope, &context)?;

    let list_bytes = read(&layout.document(DocumentArg::Revocations))?;
    let list_envelope: SignatureEnvelope = from_json(
        &read(&layout.signature(DocumentArg::Revocations))?,
        "revocations.json.sig",
    )?;
    let list = verify::verify_signed_revocations(&list_bytes, &list_envelope, &index, &context, 1)?;

    eprintln!(
        "verified {} index sequence {} ({} packages) and revocation list sequence {} ({} entries)",
        index.trust_domain.as_str(),
        index.sequence,
        index.packages.len(),
        list.sequence,
        list.entries.len()
    );

    Ok(Vec::new())
}
