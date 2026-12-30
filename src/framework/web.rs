//! a bridge for emscripten
use std::ffi::{c_char, c_int, c_void, CString};
use std::sync::atomic::{AtomicBool, AtomicI8, Ordering};

static RESET: AtomicBool = AtomicBool::new(false);

/// for restarting game in place
#[no_mangle]
pub extern "C" fn host_reset() {
    RESET.store(true, Ordering::SeqCst);
}

pub fn take_reset() -> bool {
    RESET.swap(false, Ordering::SeqCst)
}

static FULLSCREEN: AtomicI8 = AtomicI8::new(-1);

#[no_mangle]
pub extern "C" fn host_fullscreen(on: c_int) {
    FULLSCREEN.store((on != 0) as i8, Ordering::SeqCst);
}

pub fn take_fullscreen() -> Option<bool> {
    match FULLSCREEN.swap(-1, Ordering::SeqCst) {
        -1 => None,
        on => Some(on != 0),
    }
}

extern "C" {
    pub fn emscripten_set_main_loop_arg(
        func: unsafe extern "C" fn(*mut c_void),
        arg: *mut c_void,
        fps: c_int,
        simulate_infinite_loop: c_int,
    );
    pub fn emscripten_cancel_main_loop();
    fn emscripten_run_script(script: *const c_char);
}

fn eval(script: &str) {
    if let Ok(script) = CString::new(script) {
        unsafe { emscripten_run_script(script.as_ptr()) }
    }
}


pub fn flush() {
    eval("window.host && window.host.flush()");
}


pub fn export_data(name: &str) {
    eval(&format!("window.host && window.host.exportData('{}')", name.trim_start_matches('/')));
}

pub fn import_data(slots: &[(String, bool)]) {
    let list: Vec<String> =
        slots.iter().map(|(name, used)| format!("['{}',{}]", name.trim_start_matches('/'), used)).collect();
    eval(&format!("window.host && window.host.importData([{}])", list.join(",")));
}

pub fn set_fullscreen(on: bool) {
    eval(&format!("window.host && window.host.setFullscreen({})", on));
}

pub fn exit() {
    eval("window.host && window.host.exit()");
}
pub fn open_url(url: &str) {
    eval(&format!("window.open('{}', '_blank', 'noopener')", url));
}
