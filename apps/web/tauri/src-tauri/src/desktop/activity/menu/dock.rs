//! AppKit asks its delegate for a fresh menu on every Dock context click.
//! The runtime still owns the delegate, window activation and termination.
use std::{cell::RefCell, ptr};

use objc2::{
    DefinedClass, MainThreadMarker, MainThreadOnly, define_class, ffi, msg_send,
    rc::Retained,
    runtime::{AnyObject, Imp, Sel},
    sel,
};
use objc2_app_kit::{NSApplication, NSMenu, NSMenuItem};
use objc2_foundation::{NSObject, NSObjectProtocol, NSString};
use tauri::{AppHandle, Manager};

use super::{
    AGENTS, AppRuntime, Controller, FAILED, FILES, Labels, OPEN, PAUSE, WAITING, action,
    destination,
};

struct Command {
    app: AppHandle<AppRuntime>,
    id: &'static str,
}

define_class!(
    // SAFETY: No custom destruction. Instances and their menu callbacks are
    // confined to AppKit's main thread.
    #[unsafe(super = NSObject)]
    #[thread_kind = MainThreadOnly]
    #[ivars = Command]
    #[name = "RoxDockAction"]
    struct DockAction;
    unsafe impl NSObjectProtocol for DockAction {}

    impl DockAction {
        // The Dock may send nil. Never derive a route from its sender.
        #[unsafe(method(roxDockAction:))]
        fn run(&self, _sender: Option<&AnyObject>) {
            let command = self.ivars();
            action(&command.app, command.id);
        }
    }
);

thread_local! {
    // NSMenuItem.target is weak. Targets survive menu copies, but contain
    // neither a snapshot nor an agent/session identifier.
    static ACTIONS: RefCell<Vec<Retained<DockAction>>> = const { RefCell::new(Vec::new()) };
}

fn menu(mtm: MainThreadMarker, actions: &[Retained<DockAction>]) -> Option<Retained<NSMenu>> {
    let controller = actions.first()?.ivars().app.try_state::<Controller>()?;
    let input = *controller.inputs.borrow();
    if input.shutdown {
        return None;
    }
    let report = input.report;
    let labels = Labels::new(input, report.signal());
    let menu = NSMenu::new(mtm);
    menu.setAutoenablesItems(false);
    for title in [&labels.title, &labels.counts] {
        let item = NSMenuItem::new(mtm);
        item.setTitle(&NSString::from_str(title));
        item.setEnabled(false);
        menu.addItem(&item);
    }
    for target in actions {
        let id = target.ivars().id;
        if id == WAITING || id == OPEN {
            menu.addItem(&NSMenuItem::separatorItem(mtm));
        }
        let title = match id {
            WAITING => &labels.waiting,
            FAILED => &labels.failed,
            AGENTS => &labels.agents,
            FILES => &labels.files,
            OPEN => labels.open,
            PAUSE => labels.toggle,
            _ => continue,
        };
        let item = NSMenuItem::new(mtm);
        item.setTitle(&NSString::from_str(title));
        item.setEnabled(match id {
            OPEN => true,
            PAUSE => !report.reduced_motion,
            _ => destination(id, report).is_some(),
        });
        // SAFETY: Only DockAction instances are stored in ACTIONS, and the
        // selector takes one nullable object. No Quit item: macOS supplies it.
        unsafe {
            item.setTarget(Some(target));
            item.setAction(Some(sel!(roxDockAction:)));
        }
        menu.addItem(&item);
    }
    Some(menu)
}

type MenuCallback = extern "C-unwind" fn(&AnyObject, Sel, &NSApplication) -> *mut NSMenu;

extern "C-unwind" fn dock_menu(_: &AnyObject, _: Sel, _: &NSApplication) -> *mut NSMenu {
    let Some(mtm) = MainThreadMarker::new() else {
        return ptr::null_mut();
    };
    let result = ACTIONS.try_with(|targets| menu(mtm, &targets.try_borrow().ok()?));
    match result {
        Ok(Some(menu)) => Retained::autorelease_return(menu),
        _ => ptr::null_mut(),
    }
}

pub(in super::super) fn install(handle: &AppHandle<AppRuntime>) {
    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    let app = NSApplication::sharedApplication(mtm);
    let Some(delegate) = app.delegate() else {
        return;
    };
    let obj: &AnyObject = (*delegate).as_ref();
    let class = obj.class();
    let selector = sel!(applicationDockMenu:);
    // The pinned CEF and wry backends each own an app-local delegate. Leave
    // other backends and any existing or inherited implementation alone.
    if !matches!(
        class.name().to_bytes(),
        b"CefWinitAppDelegate" | b"TaoAppDelegateParent"
    ) || class.instance_method(selector).is_some()
    {
        return;
    }
    // SAFETY: The optional NSApplicationDelegate method has encoding @@:@
    // (autoreleased NSMenu, receiver, selector, NSApplication). Erase only
    // its function-pointer type for the runtime. The callback uses no ivars
    // of the delegate. class_addMethod never replaces an existing method.
    let installed = unsafe {
        ffi::class_addMethod(
            ptr::from_ref(class).cast_mut(),
            selector,
            std::mem::transmute::<MenuCallback, Imp>(dock_menu),
            c"@@:@".as_ptr(),
        )
    };
    if !installed.as_bool() {
        tracing::warn!("Dock menu unavailable");
        return;
    }
    let actions = [WAITING, FAILED, OPEN, AGENTS, FILES, PAUSE]
        .into_iter()
        .map(|id| {
            let target = DockAction::alloc(mtm).set_ivars(Command {
                app: handle.clone(),
                id,
            });
            // SAFETY: Standard NSObject init after setting the command ivars.
            unsafe { msg_send![super(target), init] }
        })
        .collect();
    ACTIONS.set(actions);
}

pub(in super::super) fn shutdown() {
    ACTIONS.take();
}
