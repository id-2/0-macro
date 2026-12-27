//! The same menu works without a mouse event or a tooltip on Linux.
use tauri::{
    AppHandle, Emitter, EventTarget, Manager,
    image::Image,
    menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem},
    tray::{TrayIcon, TrayIconBuilder},
};

use super::{
    Controller, Inputs, MAIN, art,
    model::{Locale, Signal},
};
use crate::{AppRuntime, desktop::main_window};

const OPEN: &str = "rox.show";
const AGENTS: &str = "rox.agents";
const FILES: &str = "rox.transfers";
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

fn action(app: &AppHandle<AppRuntime>, event: MenuEvent) {
    let id = event.id().as_ref();
    match id {
        OPEN => main_window::reveal(app),
        AGENTS | FILES => {
            let Some(controller) = app.try_state::<Controller>() else {
                return;
            };
            if !controller.inputs.borrow().report.connected {
                return;
            }
            let destination = if id == AGENTS { "agents" } else { "transfers" };
            // A recreated webview cannot receive actions until its listeners exist.
            if app.get_webview_window(MAIN).is_none() {
                controller.inputs.send_modify(|v| {
                    v.pending = Some(destination);
                    v.report = v.report.disconnected();
                });
            } else {
                open_section(app, destination);
            }
            main_window::reveal(app);
        }
        #[cfg(not(target_os = "linux"))]
        PAUSE => {
            if let Some(controller) = app.try_state::<Controller>() {
                controller.inputs.send_modify(|v| v.paused = !v.paused);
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
        #[cfg(not(target_os = "linux"))]
        let pause = item(PAUSE, "Pause animations", true)?;
        let quit = item(QUIT, "Quit Rox", true)?;
        let menu = Menu::with_items(
            app,
            &[
                &status,
                &counts,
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
            .on_menu_event(action)
            .build(app)?;
        Ok(Self {
            tray,
            status,
            counts,
            open,
            agents,
            files,
            #[cfg(not(target_os = "linux"))]
            pause,
            quit,
        })
    }

    pub(super) fn frame(&self, signal: Signal, ms: u64) -> tauri::Result<()> {
        self.tray
            .set_icon_with_as_template(Some(icon(signal, ms)), cfg!(target_os = "macos"))
    }

    pub(super) fn update(&self, input: Inputs, signal: Signal) -> tauri::Result<()> {
        let r = input.report;
        let ru = r.locale == Locale::Ru;
        let text = |en: &'static str, ru_text: &'static str| if ru { ru_text } else { en };
        let title = format!("Rox  ·  {}", signal.label(r.locale));
        self.status.set_text(&title)?;
        self.open.set_text(text("Show Rox", "Открыть Rox"))?;
        let (running, waiting, failed) = (r.running, r.waiting, r.failed);
        self.counts.set_text(if ru {
            format!("В работе {running}  ·  Ждут {waiting}  ·  Ошибки {failed}")
        } else {
            format!("Working {running}  ·  Waiting {waiting}  ·  Failed {failed}")
        })?;
        let total = u64::from(running) + u64::from(waiting) + u64::from(failed);
        self.agents
            .set_text(format!("{}  ·  {total}", text("Agents", "Агенты")))?;
        self.agents.set_enabled(r.connected)?;
        let mut files = text("Transfers", "Передачи").to_owned();
        if r.downloads > 0 {
            files.push_str(&format!("  ↓ {}", r.downloads));
        }
        if r.uploads > 0 {
            files.push_str(&format!("  ↑ {}", r.uploads));
        }
        self.files.set_text(files)?;
        self.files.set_enabled(r.connected)?;
        #[cfg(not(target_os = "linux"))]
        {
            let toggle = if r.reduced_motion {
                text("Reduced motion", "Движение уменьшено")
            } else if input.paused {
                text("Resume animations", "Включить анимацию")
            } else {
                text("Pause animations", "Приостановить анимацию")
            };
            self.pause.set_text(toggle)?;
            self.pause.set_enabled(!r.reduced_motion)?;
        }
        self.quit.set_text(text("Quit Rox", "Выйти из Rox"))?;
        #[cfg(not(target_os = "linux"))]
        self.tray.set_tooltip(Some(&title))?;
        Ok(())
    }
}
