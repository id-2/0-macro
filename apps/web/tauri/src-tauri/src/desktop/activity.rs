//! Event-driven desktop status for both wry and Chromium. Only the latest
//! aggregate is relevant. JS never runs a background frame loop.
mod art;
#[cfg(target_os = "macos")]
mod macos;
mod menu;
mod model;
#[cfg(test)]
mod test;

use crate::AppRuntime;
use menu::StatusMenu;
use model::{Playback, Report};
use std::{
    sync::{Arc, Mutex, PoisonError, Weak},
    time::Duration,
};
use tauri::{AppHandle, Emitter, EventTarget, Listener, Manager};
use tokio::sync::{oneshot, watch};
use tokio::time::Instant;

const MAIN: &str = "main";

#[derive(Clone, Copy, Default, PartialEq, Eq)]
struct Inputs {
    report: Report,
    paused: bool,
    #[cfg(target_os = "macos")]
    pin: Option<menu::Pin>,
    pending: Option<&'static str>,
    shutdown: bool,
}

impl Inputs {
    // A reset can arrive after a window loss has already zeroed every count.
    // Its newer sequence must still revoke a queued route. Older reports
    // must leave both the current document and its pending command alone.
    fn accept(&mut self, report: Report) -> bool {
        let sequence = self.report.sequence;
        let changed = self.report.accept(report);
        if !report.connected && (changed || self.report.sequence != sequence) {
            self.disconnect(report);
            return self.pending.take().is_some() || changed;
        }
        changed
    }

    // Re-check at the UI boundary. While a Dock bitmap was being rendered,
    // the window may have navigated, signed out or entered shutdown.
    fn can_present(&self, mut frame: Self) -> bool {
        // A heartbeat advances ordering without changing the image. Keep
        // generation and all visible state in the comparison.
        frame.report.sequence = self.report.sequence;
        !self.shutdown && *self == frame
    }

    // Delivery can race a new measurement. Preserve the newer counts while
    // clearing only the command delivered to this connected document.
    fn delivered(&mut self, frame: Self) -> bool {
        if self.shutdown
            || !self.report.connected
            || self.report.generation != frame.report.generation
            || self.pending != frame.pending
        {
            return false;
        }
        self.pending.take().is_some()
    }

    // A menu-bar counter is opt-in for one connected document. Preserve the
    // animation preference and any generic navigation queued for its successor.
    fn disconnect(&mut self, report: Report) {
        self.report = report;
        #[cfg(target_os = "macos")]
        {
            self.pin = None;
        }
    }
}

struct Controller {
    inputs: watch::Sender<Inputs>,
    // Our only lasting reference to the tray; Tauri releases its own on the
    // main thread after `RunEvent::Exit`. AppKit aborts the process when a
    // status item is released on another thread, so `render` holds a `Weak`.
    tray: Mutex<Option<Arc<StatusMenu>>>,
}

// libappindicator-sys 0.9 panics if dlopen fails, before Tauri can return
// an error. Try the same sonames in order and keep the handle until the
// tray has acquired its own reference. The desktop works without a tray.
#[cfg(target_os = "linux")]
fn load_indicator() -> Option<libloading::Library> {
    [
        "libayatana-appindicator3.so.1",
        "libappindicator3.so.1",
        "libayatana-appindicator3.so",
        "libappindicator3.so",
    ]
    .into_iter()
    .find_map(|name| {
        // SAFETY: Only load the same system GTK libraries as tray-icon,
        // on the GTK thread during setup. No symbol pointers escape.
        unsafe { libloading::Library::new(name) }.ok()
    })
}

pub(crate) fn install(app: &AppHandle<AppRuntime>) {
    #[cfg(target_os = "linux")]
    let Some(_indicator) = load_indicator() else {
        tracing::warn!("AppIndicator unavailable, starting without a system tray");
        return;
    };
    let mut initial = Inputs::default();
    // Before first paint respect the native setting on macOS. On Windows
    // wait for the webview to report the user's OS preference.
    #[cfg(target_os = "macos")]
    {
        initial.report.reduced_motion = macos::reduce_motion();
    }
    #[cfg(not(target_os = "macos"))]
    {
        initial.report.reduced_motion = true;
    }
    let (inputs, updates) = watch::channel(initial);
    let tray = StatusMenu::install(app)
        .inspect_err(|error| tracing::warn!(?error, "system tray unavailable"))
        .ok()
        .map(Arc::new);
    if tray.is_none() && !cfg!(target_os = "macos") {
        return;
    }
    let painter = tray.as_ref().map(Arc::downgrade).unwrap_or_default();
    app.manage(Controller {
        inputs: inputs.clone(),
        tray: Mutex::new(tray),
    });
    #[cfg(target_os = "macos")]
    menu::dock::install(app);
    // The login screen has no account snapshot. Its OS preference must
    // never acknowledge or revoke a pending navigation command.
    let preferences = inputs.clone();
    app.listen("rox-desktop-motion", move |event| {
        let Ok(reduced) = serde_json::from_str::<bool>(event.payload()) else {
            return;
        };
        preferences.send_if_modified(|state| {
            if state.report.connected || state.report.reduced_motion == reduced {
                return false;
            }
            state.report.reduced_motion = reduced;
            true
        });
    });
    let handle = app.clone();
    app.listen("rox-desktop-activity", move |event| {
        let Some(report) = Report::parse(event.payload()) else {
            return;
        };
        let mut resync = None;
        inputs.send_if_modified(|state| {
            if state.report.generation != report.generation {
                resync = Some(state.report.generation);
                return false;
            }
            let first = report.connected && !state.report.connected;
            let changed = state.accept(report);
            if first && changed {
                resync = Some(report.generation);
            }
            changed
        });
        // Reply after releasing the watch lock. The main window always
        // installs its menu listener before publishing its first snapshot.
        if let Some(generation) = resync {
            let _ = handle.emit_to(
                EventTarget::webview_window(MAIN),
                "rox-desktop-open",
                serde_json::json!({ "generation": generation, "supportsProgress": true, "supportsMaterial": true }),
            );
        }
    });
    tauri::async_runtime::spawn(render(app.clone(), painter, updates));
}

// Reloads and renderer crashes can discard the JS cleanup without destroying
// the window. A pending menu action belongs to the replacement document.
pub(crate) fn on_document_lost(app: &AppHandle<AppRuntime>, label: &str) {
    if label == MAIN
        && let Some(controller) = app.try_state::<Controller>()
    {
        controller
            .inputs
            .send_modify(|v| v.disconnect(v.report.next_document()));
    }
}

pub(crate) fn on_window(app: &AppHandle<AppRuntime>, label: &str, event: &tauri::WindowEvent) {
    if label != MAIN {
        return;
    }
    let Some(controller) = app.try_state::<Controller>() else {
        return;
    };
    match event {
        tauri::WindowEvent::Destroyed => controller.inputs.send_modify(|v| {
            v.disconnect(v.report.next_document());
            v.pending = None;
        }),
        tauri::WindowEvent::Focused(true) => {
            let _ = app.emit_to(EventTarget::webview_window(MAIN), "rox-desktop-ready", ());
        }
        _ => {}
    }
}

/// Runs on the main thread, from `RunEvent::Exit`.
pub(crate) fn shutdown(app: &AppHandle<AppRuntime>) {
    if let Some(controller) = app.try_state::<Controller>() {
        controller.inputs.send_modify(|v| v.shutdown = true);

        let tray = controller
            .tray
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take();
        drop(tray);

        #[cfg(target_os = "macos")]
        {
            menu::dock::shutdown();
            macos::paint(None);
        }
    }
}

async fn render(
    app: AppHandle<AppRuntime>,
    tray: Weak<StatusMenu>,
    mut updates: watch::Receiver<Inputs>,
) {
    let started = Instant::now();
    let mut clock = Playback::launch();
    let mut previous = None;
    let mut last_frame = None;
    let mut last_surface = None;
    #[cfg(target_os = "macos")]
    let mut last_progress = Vec::<u8>::new();
    #[cfg(target_os = "macos")]
    let mut frames = art::progress::Frames::default();
    loop {
        let input = *updates.borrow_and_update();
        if input.shutdown {
            break;
        }
        let now = started.elapsed().as_millis() as u64;
        let tick = clock.tick(input.report, input.paused, now);
        let signal = tick.signal;
        let frame = (signal, art::frame_index(tick.frame_ms));
        let labels = (input, signal);
        let surface = art::glass::Surface {
            material: input.report.material,
            reflections: input.report.reflections.unwrap_or(true)
                && !input.paused
                && !input.report.reduced_motion,
        };
        let restyle = last_surface != Some(surface);
        let redraw = last_frame != Some(frame) || restyle;
        let relabel = previous != Some(labels);
        #[cfg(target_os = "macos")]
        let progress = input.report.visible_progress();
        #[cfg(target_os = "macos")]
        let redraw_dock = redraw || progress != last_progress;
        #[cfg(not(target_os = "macos"))]
        let redraw_dock = false;
        if redraw || redraw_dock || relabel {
            #[cfg(target_os = "macos")]
            let overlay = if redraw_dock {
                frames.get(progress, surface, signal, tick.frame_ms)
            } else {
                None
            };
            // One draw may be outstanding. A stalled UI resumes from wall time
            // without playing a backlog of obsolete frames.
            let (done, painted) = oneshot::channel();
            let menu = tray.clone();
            let handle = app.clone();
            let dispatched = app.run_on_main_thread(move || {
                let Some(controller) = handle.try_state::<Controller>() else {
                    return;
                };
                if !controller.inputs.borrow().can_present(input) {
                    let _ = done.send(false);
                    return;
                }
                let menu = menu.upgrade();
                #[cfg(target_os = "macos")]
                if let Some(bytes) = overlay.as_deref() {
                    macos::paint(Some(bytes));
                }
                if redraw
                    && let Some(menu) = &menu
                    && let Err(error) = menu.frame(signal, tick.frame_ms, surface)
                {
                    tracing::debug!(?error, "tray frame unavailable");
                }
                if relabel
                    && let Some(menu) = &menu
                    && let Err(error) = menu.update(input, signal)
                {
                    tracing::warn!(?error, "could not update tray status");
                }
                // Never hold the watch lock while emitting to a webview.
                if relabel
                    && input.report.connected
                    && let Some(route) = input.pending
                    && menu::open_section(&handle, route)
                {
                    controller.inputs.send_if_modified(|v| v.delivered(input));
                }
                let _ = done.send(true);
            });
            if dispatched.is_err() {
                break;
            }
            match painted.await {
                Ok(true) => {}
                Ok(false) => continue,
                Err(_) => break,
            }
            #[cfg(target_os = "macos")]
            if redraw_dock {
                last_progress.clear();
                last_progress.extend_from_slice(progress);
            }
            previous = Some(labels);
            last_frame = Some(frame);
            last_surface = Some(surface);
        }
        let Some(delay) = tick.wake_ms else {
            if updates.changed().await.is_err() {
                break;
            }
            continue;
        };
        // AppIndicator writes a PNG for each change. Sample fewer intermediate
        // poses on Linux but keep the same wall-clock phase across platforms.
        #[cfg(target_os = "linux")]
        let delay = delay.max(120);
        // Include the cost of the AppKit draw in the frame budget.
        let deadline = started + Duration::from_millis(now + delay);
        tokio::select! {
            changed = updates.changed() => if changed.is_err() { break; },
            _ = tokio::time::sleep_until(deadline) => {}
        }
    }
}
