use libloading::{Library, Symbol};
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;

pub static BLOCK: AtomicBool = AtomicBool::new(false);

const K_CG_SESSION_EVENT_TAP: u32 = 1;
const K_CG_HEAD_INSERT_EVENT_TAP: u32 = 0;
const K_CG_EVENT_TAP_OPTION_DEFAULT: u32 = 0;

// Maska za MouseMoved (5), LeftMouseDragged (6), ScrollWheel (22)
const EVENT_MASK: u64 = (1 << 5) | (1 << 6) | (1 << 22);

type TapCallback = extern "C" fn(*mut c_void, u32, *mut c_void, *mut c_void) -> *mut c_void;

extern "C" fn tap_callback(
    _proxy: *mut c_void,
    _event_type: u32,
    event: *mut c_void,
    _user_info: *mut c_void,
) -> *mut c_void {
    if BLOCK.load(Ordering::Relaxed) {
        std::ptr::null_mut()
    } else {
        event
    }
}

pub fn start() {
    thread::spawn(|| unsafe {
        let Ok(cg) = Library::new("/System/Library/Frameworks/CoreGraphics.framework/CoreGraphics") else {
            return;
        };
        let Ok(cf) = Library::new("/System/Library/Frameworks/CoreFoundation.framework/CoreFoundation") else {
            return;
        };

        let tap_create: Symbol<
            unsafe extern "C" fn(u32, u32, u32, u64, TapCallback, *mut c_void) -> *mut c_void,
        > = cg.get(b"CGEventTapCreate").unwrap();
        let create_source: Symbol<
            unsafe extern "C" fn(*const c_void, *mut c_void, isize) -> *mut c_void,
        > = cf.get(b"CFMachPortCreateRunLoopSource").unwrap();
        let current_loop: Symbol<unsafe extern "C" fn() -> *mut c_void> =
            cf.get(b"CFRunLoopGetCurrent").unwrap();
        let add_source: Symbol<unsafe extern "C" fn(*mut c_void, *mut c_void, *const c_void)> =
            cf.get(b"CFRunLoopAddSource").unwrap();
        let run_loop: Symbol<unsafe extern "C" fn()> = cf.get(b"CFRunLoopRun").unwrap();
        let tap_enable: Symbol<unsafe extern "C" fn(*mut c_void, bool)> =
            cg.get(b"CGEventTapEnable").unwrap();
        let k_cf_run_loop_common_modes: Symbol<*const *const c_void> =
            cf.get(b"kCFRunLoopCommonModes").unwrap();

        let tap = tap_create(
            K_CG_SESSION_EVENT_TAP,
            K_CG_HEAD_INSERT_EVENT_TAP,
            K_CG_EVENT_TAP_OPTION_DEFAULT,
            EVENT_MASK,
            tap_callback,
            std::ptr::null_mut(),
        );
        if tap.is_null() {
            eprintln!("Upozorenje: CGEventTap nije pokrenut (provjeri Accessibility dozvole).");
            return;
        }

        let source = create_source(std::ptr::null(), tap, 0);
        add_source(current_loop(), source, **k_cf_run_loop_common_modes);
        tap_enable(tap, true);
        run_loop();
    });
}