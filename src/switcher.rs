use libloading::{Library, Symbol};
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, Ordering};
use std::{thread, time::Duration};

const COMMAND: u16 = 55;
const TAB: u16 = 48;
const COMMAND_FLAG: u64 = 0x0010_0000;
const SHIFT_FLAG: u64 = 0x0002_0000;

static HOLDING: AtomicBool = AtomicBool::new(false);

pub fn key(code: u16, down: bool, flags: u64) -> Result<(), libloading::Error> {
    unsafe {
        let cg = Library::new("/System/Library/Frameworks/CoreGraphics.framework/CoreGraphics")?;
        let cf = Library::new("/System/Library/Frameworks/CoreFoundation.framework/CoreFoundation")?;

        let create: Symbol<unsafe extern "C" fn(*const c_void, u16, bool) -> *mut c_void> =
            cg.get(b"CGEventCreateKeyboardEvent")?;
        let set_flags: Symbol<unsafe extern "C" fn(*mut c_void, u64)> = cg.get(b"CGEventSetFlags")?;
        let post: Symbol<unsafe extern "C" fn(u32, *mut c_void)> = cg.get(b"CGEventPost")?;
        let release: Symbol<unsafe extern "C" fn(*mut c_void)> = cf.get(b"CFRelease")?;

        let event = create(std::ptr::null(), code, down);
        if !event.is_null() {
            set_flags(event, flags);
            post(0, event);
            release(event);
        }
    }
    thread::sleep(Duration::from_millis(10));
    Ok(())
}

/// Drži Cmd i pritišće Tab (udesno) ili Shift+Tab (ulijevo)
pub fn step(steps: i32) -> Result<(), libloading::Error> {
    if !HOLDING.swap(true, Ordering::SeqCst) {
        key(COMMAND, true, COMMAND_FLAG)?;
    }
    let flags = if steps > 0 { COMMAND_FLAG } else { COMMAND_FLAG | SHIFT_FLAG };
    for _ in 0..steps.abs() {
        key(TAB, true, flags)?;
        key(TAB, false, flags)?;
    }
    Ok(())
}

/// Pušta Cmd kad se prst digne, čime se bira aplikacija
pub fn release() -> Result<(), libloading::Error> {
    if HOLDING.swap(false, Ordering::SeqCst) {
        key(COMMAND, false, 0)?;
    }
    Ok(())
}