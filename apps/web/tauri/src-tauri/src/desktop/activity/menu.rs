//! Shared state for the system tray, menu bar and Dock.
#[cfg(target_os = "macos")]
pub(super) mod dock;
#[cfg(test)]
mod test;

use std::fmt::Write;
use tauri::{
    AppHandle, Emitter, EventTarget, Manager,
    image::Image,
    menu::{Menu, MenuItem, PredefinedMenuItem},
    tray::{TrayIcon, TrayIconBuilder},
};

use super::{
    Controller, Inputs, MAIN, art,
    model::{Locale, Report, Signal},
};
use crate::{AppRuntime, desktop::main_window};

const OPEN: &str = "rox.show";
const AGENTS: &str = "rox.agents";
const FILES: &str = "rox.transfers";
const WAITING: &str = "rox.waiting";
const FAILED: &str = "rox.failed";
#[cfg(not(target_os = "linux"))]
const PAUSE: &str = "rox.motion";
const QUIT: &str = "rox.quit";

pub(super) struct StatusMenu {
    tray: TrayIcon<AppRuntime>,
    status: MenuItem<AppRuntime>,
    counts: MenuItem<AppRuntime>,
    open: MenuItem<AppRuntime>,
    agents: MenuItem<AppRuntime>,
    files: MenuItem<AppRuntime>,
    waiting: MenuItem<AppRuntime>,
    failed: MenuItem<AppRuntime>,
    #[cfg(not(target_os = "linux"))]
    pause: MenuItem<AppRuntime>,
    quit: MenuItem<AppRuntime>,
}

fn icon(signal: Signal, ms: u64) -> Image<'static> {
    Image::new(
        art::tray(signal.track(), ms),
        art::TRAY_SIZE,
        art::TRAY_SIZE,
    )
}

// The main window resolves the next session locally. Re-check at click time:
// a session may already have settled while the menu was open.
fn destination(id: &str, report: Report) -> Option<&'static str> {
    if !report.connected {
        return None;
    }
    match id {
        AGENTS => Some("agents"),
        FILES => Some("transfers"),
        WAITING if report.waiting > 0 => Some("waiting"),
        FAILED if report.failed > 0 => Some("failed"),
        _ => None,
    }
}

fn show_progress(signal: Signal, values: &[u8], agents: &mut String, files: &mut String) {
    let label = match signal {
        Signal::Running => agents,
        Signal::Upload => files,
        _ => return,
    };
    for (index, percent) in values.iter().take(3).enumerate() {
        if index == 0 {
            label.push_str("  ·");
        }
        let _ = write!(label, "  {percent}%");
    }
}

fn action(app: &AppHandle<AppRuntime>, id: &str) {
    if app
        .try_state::<Controller>()
        .is_none_or(|c| c.inputs.borrow().shutdown)
    {
        return;
    }
    match id {
        OPEN => main_window::reveal(app),
        AGENTS | FILES | WAITING | FAILED => {
            let Some(controller) = app.try_state::<Controller>() else {
                return;
            };
            let Some(route) = destination(id, controller.inputs.borrow().report) else {
                return;
            };
            // Only generic sections can be replayed in a replacement document.
            // An agent queue belongs to the viewer who opened this menu.
            if app.get_webview_window(MAIN).is_none() {
                controller.inputs.send_modify(|v| {
                    v.pending = matches!(id, AGENTS | FILES).then_some(route);
                    v.report = v.report.disconnected();
                });
            } else {
                open_section(app, route);
            }
            main_window::reveal(app);
        }
        #[cfg(not(target_os = "linux"))]
        PAUSE => {
            if let Some(controller) = app.try_state::<Controller>() {
                controller.inputs.send_if_modified(|v| {
                    if v.report.reduced_motion {
                        return false;
                    }
                    v.paused = !v.paused;
                    true
                });
            }
        }
        QUIT => app.exit(0),
        _ => {}
    }
}

pub(super) fn open_section(app: &AppHandle<AppRuntime>, destination: &str) {
    if let Err(error) = app.emit_to(
        EventTarget::webview_window(MAIN),
        "rox-desktop-open",
        destination,
    ) {
        tracing::warn!(?error, "could not open activity from tray");
    }
}

impl StatusMenu {
    pub(super) fn install(app: &AppHandle<AppRuntime>) -> tauri::Result<Self> {
        let item = |id: &str, text: &str, enabled: bool| {
            MenuItem::with_id(app, id, text, enabled, None::<&str>)
        };
        let status = MenuItem::new(app, "Rox", false, None::<&str>)?;
        let counts = MenuItem::new(app, "…", false, None::<&str>)?;
        let open = item(OPEN, "Show Rox", true)?;
        let agents = item(AGENTS, "Agents", false)?;
        let files = item(FILES, "Transfers", false)?;
        let waiting = item(WAITING, "Next request for input", false)?;
        let failed = item(FAILED, "Next item needing attention", false)?;
        #[cfg(not(target_os = "linux"))]
        let pause = item(PAUSE, "Pause animations", true)?;
        let quit = item(QUIT, "Quit Rox", true)?;
        let menu = Menu::with_items(
            app,
            &[
                &status,
                &counts,
                &PredefinedMenuItem::separator(app)?,
                &waiting,
                &failed,
                &PredefinedMenuItem::separator(app)?,
                &open,
                &agents,
                &files,
                &PredefinedMenuItem::separator(app)?,
                #[cfg(not(target_os = "linux"))]
                &pause,
                &quit,
            ],
        )?;
        let tray = TrayIconBuilder::with_id("rox.activity")
            .menu(&menu)
            .show_menu_on_left_click(true)
            .icon(icon(Signal::Idle, 0))
            .icon_as_template(cfg!(target_os = "macos"))
            .tooltip("Rox")
            .on_menu_event(|app, event| action(app, event.id().as_ref()))
            .build(app)?;
        Ok(Self {
            tray,
            status,
            counts,
            open,
            agents,
            files,
            waiting,
            failed,
            #[cfg(not(target_os = "linux"))]
            pause,
            quit,
        })
    }

    pub(super) fn frame(
        &self,
        signal: Signal,
        ms: u64,
        surface: art::glass::Surface,
    ) -> tauri::Result<()> {
        let image =
            if cfg!(target_os = "macos") || surface.material == super::model::Material::Titanium {
                icon(signal, ms)
            } else {
                let mut rgba = art::tray(signal.track(), ms).to_vec();
                surface.apply(&mut rgba, art::TRAY_SIZE as usize, 0, signal.track(), ms);
                Image::new_owned(rgba, art::TRAY_SIZE, art::TRAY_SIZE)
            };
        self.tray
            .set_icon_with_as_template(Some(image), cfg!(target_os = "macos"))
    }

    pub(super) fn update(&self, input: Inputs, signal: Signal) -> tauri::Result<()> {
        let labels = Labels::new(input, signal);
        #[cfg(not(target_os = "linux"))]
        self.tray.set_tooltip(Some(&labels.title))?;
        self.status.set_text(labels.title)?;
        self.counts.set_text(labels.counts)?;
        self.open.set_text(labels.open)?;
        self.agents.set_text(labels.agents)?;
        self.files.set_text(labels.files)?;
        self.waiting.set_text(labels.waiting)?;
        self.failed.set_text(labels.failed)?;
        self.quit.set_text(labels.quit)?;
        let report = input.report;
        self.agents
            .set_enabled(destination(AGENTS, report).is_some())?;
        self.files
            .set_enabled(destination(FILES, report).is_some())?;
        self.waiting
            .set_enabled(destination(WAITING, report).is_some())?;
        self.failed
            .set_enabled(destination(FAILED, report).is_some())?;
        #[cfg(not(target_os = "linux"))]
        {
            self.pause.set_text(labels.toggle)?;
            self.pause.set_enabled(!report.reduced_motion)?;
        }
        Ok(())
    }
}

struct Labels {
    title: String,
    counts: String,
    open: &'static str,
    agents: String,
    files: String,
    waiting: String,
    failed: String,
    #[cfg(not(target_os = "linux"))]
    toggle: &'static str,
    quit: &'static str,
}

impl Labels {
    fn new(input: Inputs, signal: Signal) -> Self {
        let r = input.report;
        let ru = r.locale == Locale::Ru;
        let text = |en: &'static str, ru_text: &'static str| if ru { ru_text } else { en };
        let title = format!("Rox  ·  {}", signal.label(r.locale));
        let (running, waiting, failed) = (r.running, r.waiting, r.failed);
        let counts = if ru {
            format!("В работе {running}  ·  Ждут {waiting}  ·  Внимание {failed}")
        } else {
            format!("Working {running}  ·  Waiting {waiting}  ·  Attention {failed}")
        };
        let total = u64::from(running) + u64::from(waiting) + u64::from(failed);
        let mut agents = format!("{}  ·  {total}", text("Agents", "Агенты"));
        let mut files = text("Transfers", "Передачи").to_owned();
        if r.downloads > 0 {
            files.push_str(&format!("  ↓ {}", r.downloads));
        }
        if r.uploads > 0 {
            files.push_str(&format!("  ↑ {}", r.uploads));
        }
        show_progress(signal, r.visible_progress(), &mut agents, &mut files);

        #[cfg(not(target_os = "linux"))]
        let toggle = if r.reduced_motion {
            text("Reduced motion", "Движение уменьшено")
        } else if input.paused {
            text("Resume animations", "Включить анимацию")
        } else {
            text("Pause animations", "Приостановить анимацию")
        };

        Self {
            title,
            counts,
            agents,
            files,
            open: text("Show Rox", "Открыть Rox"),
            waiting: format!(
                "{}  ·  {waiting}",
                text("Next decision", "Следующее решение")
            ),
            failed: format!(
                "{}  ·  {failed}",
                text("Next item needing attention", "Требует внимания")
            ),
            #[cfg(not(target_os = "linux"))]
            toggle,
            quit: text("Quit Rox", "Выйти из Rox"),
        }
    }
}
