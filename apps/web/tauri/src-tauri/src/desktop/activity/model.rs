//! A single phase spans authentication, task and transfer changes. Only
//! the tempo and the status overlay change when a new report arrives.
use super::art::{INTRO_MS, next_change};
use serde::Deserialize;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum Transfer {
    #[default]
    Idle,
    Success,
    Error,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum Locale {
    #[default]
    En,
    Ru,
}

/// Materials affect only the application mark. The menu-bar icon stays a template.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(super) enum Material {
    #[default]
    #[serde(alias = "titanium")]
    Clear,
    Frost,
    Prism,
}

/// Fractions come only from observed plan steps or transferred bytes.
/// The 512-byte message limit also bounds the temporary vector on decode.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(try_from = "Vec<u8>")]
pub(super) struct Progress {
    values: [u8; 3],
    len: usize,
}

impl TryFrom<Vec<u8>> for Progress {
    type Error = &'static str;

    fn try_from(input: Vec<u8>) -> Result<Self, Self::Error> {
        let mut result = Self::default();
        if input.len() > result.values.len() || input.iter().any(|p| *p > 100) {
            return Err("invalid progress");
        }
        result.len = input.len();
        result.values[..result.len].copy_from_slice(&input);
        Ok(result)
    }
}

/// No session IDs, paths or free text cross the IPC boundary.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub(super) struct Report {
    #[serde(default)]
    pub(super) generation: u32,
    // After the first sequenced report only newer reports from this
    // document may update the menu.
    #[serde(default)]
    pub(super) sequence: u64,
    pub(super) connected: bool,
    pub(super) running: u32,
    pub(super) waiting: u32,
    pub(super) failed: u32,
    pub(super) uploads: u32,
    pub(super) downloads: u32,
    pub(super) transfer: Transfer,
    #[serde(default)]
    pub(super) progress: Progress,
    #[serde(default)]
    pub(super) upload_progress: Progress,
    #[serde(default)]
    pub(super) material: Material,
    #[serde(default)]
    pub(super) reflections: Option<bool>,
    pub(super) reduced_motion: bool,
    pub(super) locale: Locale,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Signal {
    Idle,
    Running,
    Waiting,
    Error,
    Upload,
    Download,
    Success,
    Intro,
}

impl Report {
    pub(super) fn parse(json: &str) -> Option<Self> {
        if json.len() > 512 {
            return None;
        }
        let report: Self = serde_json::from_str(json).ok()?;
        Some(if report.connected {
            report
        } else {
            report.disconnected()
        })
    }

    /// Advance the watermark even when the counters did not change. Only
    /// changes that affect the UI need to wake the renderer.
    pub(super) fn accept(&mut self, next: Self) -> bool {
        if self.generation != next.generation
            || (self.sequence != 0 && next.sequence <= self.sequence)
        {
            return false;
        }
        self.sequence = next.sequence;
        let changed = *self != next;
        *self = next;
        changed
    }

    pub(super) fn disconnected(self) -> Self {
        Self {
            generation: self.generation,
            sequence: self.sequence,
            locale: self.locale,
            material: self.material,
            reflections: self.reflections,
            reduced_motion: self.reduced_motion,
            ..Self::default()
        }
    }

    pub(super) fn next_document(self) -> Self {
        Self {
            generation: self.generation.wrapping_add(1),
            sequence: 0,
            ..self.disconnected()
        }
    }

    #[cfg(any(target_os = "macos", test))]
    pub(super) fn visible_progress(&self) -> &[u8] {
        self.progress_for(self.signal())
    }

    // Each menu row can show its own measurements even while another signal
    // takes priority on the single Dock icon.
    pub(super) fn progress_for(&self, signal: Signal) -> &[u8] {
        if !self.connected {
            return &[];
        }
        let (progress, total) = match signal {
            Signal::Running => (&self.progress, self.running),
            Signal::Upload => (&self.upload_progress, self.uploads),
            _ => return &[],
        };
        if progress.len > total as usize {
            return &[];
        }
        &progress.values[..progress.len]
    }

    /// Fixed-point speed in eighths. Never amplify a request for attention.
    fn rate(self, signal: Signal) -> u64 {
        let count = match signal {
            Signal::Running => self.running,
            Signal::Upload => self.uploads,
            Signal::Download => self.downloads,
            _ => return 8,
        };
        match count {
            0..=2 => 9,
            3..=7 => 10,
            _ => 11,
        }
    }

    pub(super) fn signal(self) -> Signal {
        if !self.connected {
            Signal::Idle
        } else if self.waiting > 0 {
            Signal::Waiting
        } else if self.failed > 0 || self.transfer == Transfer::Error {
            Signal::Error
        } else if self.downloads > 0 {
            Signal::Download
        } else if self.uploads > 0 {
            Signal::Upload
        } else if self.transfer == Transfer::Success {
            Signal::Success
        } else if self.running > 0 {
            Signal::Running
        } else {
            Signal::Idle
        }
    }
}

impl Signal {
    pub(super) fn label(self, locale: Locale) -> &'static str {
        let (en, ru) = match self {
            Self::Idle => ("Ready", "Всё спокойно"),
            Self::Intro => ("Starting", "Запуск"),
            Self::Running => ("Working in background", "Фоновая работа"),
            Self::Waiting => ("Decision required", "Нужно решение"),
            Self::Error => ("Needs attention", "Требует внимания"),
            Self::Upload => ("Uploading", "Отправка"),
            Self::Download => ("Downloading", "Скачивание"),
            Self::Success => ("Transfer complete", "Передача завершена"),
        };
        match locale {
            Locale::Ru => ru,
            Locale::En => en,
        }
    }
}

pub(super) struct Playback {
    launching: bool,
    last_ms: u64,
    phase: u64,
    rate: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Tick {
    pub(super) signal: Signal,
    pub(super) frame_ms: u64,
    /// None means the renderer sleeps until the next change.
    pub(super) wake_ms: Option<u64>,
}

impl Playback {
    pub(super) fn launch() -> Self {
        Self {
            launching: true,
            last_ms: 0,
            phase: 0,
            rate: 8,
        }
    }
    pub(super) fn tick(&mut self, report: Report, paused: bool, now: u64) -> Tick {
        let paused = paused || report.reduced_motion;
        let mut signal = report.signal();
        self.launching &= signal == Signal::Idle && now < INTRO_MS && !paused;
        if self.launching {
            signal = Signal::Intro;
        }
        // Charge time to the previous rate before accepting the next report.
        // A pause selects the initial R and stops all scheduled native draws.
        let delta = now.saturating_sub(self.last_ms);
        self.last_ms = now;
        self.phase = if paused {
            0
        } else {
            self.phase.saturating_add(delta.saturating_mul(self.rate))
        };
        self.rate = if paused { 0 } else { report.rate(signal) };
        let frame_ms = self.phase / 8;
        let wake_ms = (!paused).then(|| {
            let ms = next_change(frame_ms);
            (ms * 8 - self.phase % 8).div_ceil(self.rate)
        });
        Tick {
            signal,
            frame_ms,
            wake_ms,
        }
    }
}
