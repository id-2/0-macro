//! Status changes interrupt the launch sequence. Updating counts within a
//! status must never restart it or keep an idle machine awake.
use super::art::INTRO_MS;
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
    pub(super) fn track(self) -> &'static str {
        match self {
            Self::Idle => "idle",
            Self::Intro => "intro",
            Self::Running => "running",
            Self::Waiting => "waiting",
            Self::Error => "error",
            Self::Upload => "upload",
            Self::Download => "download",
            Self::Success => "success",
        }
    }

    pub(super) fn label(self, locale: Locale) -> &'static str {
        let (en, ru) = match self {
            Self::Idle => ("Ready", "Всё спокойно"),
            Self::Intro => ("Starting", "Запуск"),
            Self::Running => ("Agents working", "Агенты работают"),
            Self::Waiting => ("Needs your input", "Ждут ответа"),
            Self::Error => ("Operation failed", "Ошибка"),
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
    signal: Signal,
    since_ms: u64,
    paused: bool,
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
            signal: Signal::Intro,
            since_ms: 0,
            paused: false,
        }
    }
    pub(super) fn tick(&mut self, report: Report, paused: bool, now: u64) -> Tick {
        let paused = paused || report.reduced_motion;
        let mut signal = report.signal();
        if self.signal == Signal::Intro && signal == Signal::Idle && now < INTRO_MS && !paused {
            signal = Signal::Intro;
        }
        if signal != self.signal || paused != self.paused {
            self.since_ms = now;
            self.signal = signal;
            self.paused = paused;
        }
        // Long jobs retain their symbol without a permanent frame timer.
        let (limit, interval) = match signal {
            Signal::Intro => (INTRO_MS, 54),
            Signal::Running => (2 * 3730, 98),
            Signal::Upload | Signal::Download => (3 * 1100, 100),
            _ => (0, 0),
        };
        let elapsed = now.saturating_sub(self.since_ms);
        if paused || elapsed >= limit {
            return Tick {
                signal,
                frame_ms: 0,
                wake_ms: None,
            };
        }
        Tick {
            signal,
            frame_ms: elapsed,
            wake_ms: Some((limit - elapsed).min(interval - elapsed % interval)),
        }
    }
}
