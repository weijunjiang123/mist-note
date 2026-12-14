// Native callbacks run on the window event loop. Keep Rust UI changes in update().
#[cfg(any(windows, target_os = "macos"))]
mod native {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use std::{
        ffi::c_void,
        sync::{
            atomic::{AtomicI32, Ordering},
            OnceLock,
        },
    };
    static COMMAND: AtomicI32 = AtomicI32::new(0);
    static CTX: OnceLock<eframe::egui::Context> = OnceLock::new();
    unsafe extern "C" {
        fn mist_install(handle: *mut c_void, callback: extern "C" fn(i32)) -> i32;
        fn mist_hide(due: i64);
        fn mist_remove();
        fn mist_reopen() -> i32;
    }
    extern "C" fn event(id: i32) {
        COMMAND.store(id, Ordering::Release);
        if let Some(ctx) = CTX.get() {
            ctx.request_repaint();
        }
    }
    pub fn take() -> i32 {
        COMMAND.swap(0, Ordering::AcqRel)
    }
    pub fn install(cc: &eframe::CreationContext<'_>) -> bool {
        let Ok(window) = cc.window_handle() else {
            return false;
        };
        let handle = match window.as_raw() {
            #[cfg(windows)]
            RawWindowHandle::Win32(w) => w.hwnd.get() as *mut c_void,
            #[cfg(target_os = "macos")]
            RawWindowHandle::AppKit(w) => w.ns_view.as_ptr(),
            _ => return false,
        };
        let _ = CTX.set(cc.egui_ctx.clone());
        // The eframe root window outlives the status item, removed in on_exit.
        unsafe { mist_install(handle, event) != 0 }
    }
    pub fn hide(due: i64) {
        unsafe { mist_hide(due) }
    }
    pub fn remove() {
        unsafe { mist_remove() }
    }
    pub fn reopen() -> bool {
        unsafe { mist_reopen() != 0 }
    }
}
#[cfg(not(any(windows, target_os = "macos")))]
mod native {
    pub fn take() -> i32 {
        0
    }
    pub fn install(_: &eframe::CreationContext<'_>) -> bool {
        false
    }
    pub fn hide(_: i64) {}
    pub fn remove() {}
    pub fn reopen() -> bool {
        false
    }
}
pub use native::*;
