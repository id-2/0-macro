//! The installation's files.
//!
//! | Path in the RoxD directory | Contents | Written by |
//! | --- | --- | --- |
//! | `local-modules.json` | the chosen modules | this crate |
//! | `local/bundle/` | the installed set | the installer |
//! | `local/data-formats.json` | data formats last run | this crate |
//! | `local/status/` | the status page and its data | this crate |
//! | `local/gateway/` | the gateway's configuration | this crate |
//! | `local/lock` | held by a command that changes something | this crate |

use std::{
    fs::File,
    io::{ErrorKind, Write as _},
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use local_services_core::{
    bundle, choice,
    gateway::{STATUS_FILE, STATUS_PAGE},
    ports::Store,
    status::Report,
};

#[cfg(test)]
mod test;

/// Everything of a local installation except the choice.
const DIRECTORY: &str = "local";
/// The installed set, or a link to its versioned directory.
const BUNDLE_DIRECTORY: &str = "bundle";
/// The record of data formats.
const DATA_FORMATS: &str = "data-formats.json";
/// The directory the gateway serves the status page from.
const STATUS_DIRECTORY: &str = "status";
/// The directory of the gateway's configuration.
const GATEWAY_DIRECTORY: &str = "gateway";
/// Held while a command changes something.
const LOCK: &str = "lock";
/// The status page's name there.
const STATUS_INDEX: &str = "index.html";

/// A file of the installation that could not be used.
#[derive(Debug, thiserror::Error)]
#[error("{path}")]
pub struct FileError {
    path: PathBuf,
    source: std::io::Error,
}

/// The files of the installation under one RoxD directory.
#[derive(Debug, Clone)]
pub struct Files {
    home: PathBuf,
}

/// Who may read a written file.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Readers {
    /// Only this user.
    Owner,
    /// Everyone, for the gateway's own user inside its container. The files
    /// name services and states and hold no content or keys.
    Everyone,
}

impl Files {
    /// The installation in the RoxD directory `home`.
    #[must_use]
    pub const fn new(home: PathBuf) -> Self {
        Self { home }
    }

    /// The installed set's directory.
    #[must_use]
    pub fn bundle_directory(&self) -> PathBuf {
        self.home.join(DIRECTORY).join(BUNDLE_DIRECTORY)
    }

    /// The directory of the gateway's configuration.
    #[must_use]
    pub fn gateway_directory(&self) -> PathBuf {
        self.home.join(DIRECTORY).join(GATEWAY_DIRECTORY)
    }

    /// Wait until no other command changes the installation. Others wait in
    /// turn until the returned file is dropped, also when the program is killed.
    pub fn lock(&self) -> Result<File, FileError> {
        let directory = self.home.join(DIRECTORY);
        let path = directory.join(LOCK);
        let lock = || -> std::io::Result<File> {
            std::fs::create_dir_all(&directory)?;
            let file = File::create(&path)?;
            file.lock()?;
            Ok(file)
        };
        lock().map_err(|source| FileError { path, source })
    }

    /// The directory the gateway serves the status page from.
    #[must_use]
    pub fn status_directory(&self) -> PathBuf {
        self.home.join(DIRECTORY).join(STATUS_DIRECTORY)
    }
}

fn read(path: PathBuf) -> Result<Option<String>, FileError> {
    match std::fs::read_to_string(&path) {
        Ok(text) => Ok(Some(text)),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        Err(source) => Err(FileError { path, source }),
    }
}

pub(crate) fn create_directory(path: PathBuf) -> Result<(), FileError> {
    std::fs::create_dir_all(&path).map_err(|source| FileError { path, source })
}

/// Replace `path` whole: a reader sees the old text or the new one.
pub(crate) fn write(path: PathBuf, text: &str, readers: Readers) -> Result<(), FileError> {
    let replace = || -> std::io::Result<()> {
        let directory = path.parent().unwrap_or(Path::new("."));
        std::fs::create_dir_all(directory)?;
        let mut pending = tempfile::NamedTempFile::new_in(directory)?;
        pending.write_all(text.as_bytes())?;
        #[cfg(unix)]
        if matches!(readers, Readers::Everyone) {
            use std::os::unix::fs::PermissionsExt as _;
            let permissions = std::fs::Permissions::from_mode(0o644);
            pending.as_file().set_permissions(permissions)?;
        }
        #[cfg(not(unix))]
        let _ = readers;
        pending.as_file().sync_all()?;
        pending.persist(&path).map_err(|error| error.error)?;
        Ok(())
    };
    replace().map_err(|source| FileError { path, source })
}

impl Store for Files {
    type Err = FileError;

    fn bundle(&self) -> Result<Option<String>, FileError> {
        read(self.bundle_directory().join(bundle::FILE_NAME))
    }

    fn choice(&self) -> Result<Option<String>, FileError> {
        read(self.home.join(choice::FILE_NAME))
    }

    fn set_choice(&self, text: &str) -> Result<(), FileError> {
        write(self.home.join(choice::FILE_NAME), text, Readers::Owner)
    }

    fn data_formats(&self) -> Result<Option<String>, FileError> {
        read(self.home.join(DIRECTORY).join(DATA_FORMATS))
    }

    fn set_data_formats(&self, text: &str) -> Result<(), FileError> {
        let path = self.home.join(DIRECTORY).join(DATA_FORMATS);
        write(path, text, Readers::Owner)
    }

    fn publish(&self, report: &Report) -> Result<(), FileError> {
        let directory = self.status_directory();
        let page = directory.join(STATUS_INDEX);
        if read(page.clone())?.as_deref() != Some(STATUS_PAGE) {
            write(page, STATUS_PAGE, Readers::Everyone)?;
        }
        let path = directory.join(STATUS_FILE);
        let text = serde_json::to_string(report).map_err(|error| FileError {
            path: path.clone(),
            source: error.into(),
        })?;
        write(path, &text, Readers::Everyone)
    }

    fn now(&self) -> u64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |elapsed| elapsed.as_secs())
    }
}
