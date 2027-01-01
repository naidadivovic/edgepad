use libloading::{Library, Symbol};
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::Duration;

pub static BLOCK: AtomicBool = AtomicBool::new(false);

#[repr(C)]
#[derive(Copy, Clone, Debug)]
struct CGPoint {
    x: f64,
    y: f64,
}

pub fn start() {
    thread::spawn(|| unsafe {
        let Ok(cg) = Library::new("/System/Library/Frameworks/CoreGraphics.framework/CoreGraphics")
        else {
            eprintln!("Greška: nije moguće učitati CoreGraphics.");
            return;
        };
        let Ok(cf) = Library::new("/System/Library/Frameworks/CoreFoundation.framework/CoreFoundation")
        else {
            eprintln!("Greška: nije moguće učitati CoreFoundation.");
            return;
        };

        let associate: Symbol<unsafe extern "C" fn(i32) -> i32> =
            cg.get(b"CGAssociateMouseAndMouseCursorPosition").unwrap();
        let event_create: Symbol<unsafe extern "C" fn(*mut c_void) -> *mut c_void> =
            cg.get(b"CGEventCreate").unwrap();
        let event_get_location: Symbol<unsafe extern "C" fn(*mut c_void) -> CGPoint> =
            cg.get(b"CGEventGetLocation").unwrap();
        let warp_cursor: Symbol<unsafe extern "C" fn(CGPoint) -> i32> =
            cg.get(b"CGWarpMouseCursorPosition").unwrap();
        let cf_release: Symbol<unsafe extern "C" fn(*mut c_void)> =
            cf.get(b"CFRelease").unwrap();

        let mut locked_pos: Option<CGPoint> = None;

        loop {
            let blocked = BLOCK.load(Ordering::Relaxed);
            if blocked {
                if locked_pos.is_none() {
                    let ev = event_create(std::ptr::null_mut());
                    if !ev.is_null() {
                        locked_pos = Some(event_get_location(ev));
                        cf_release(ev);
                    }
                    associate(0);
                }
                if let Some(pos) = locked_pos {
                    warp_cursor(pos);
                }
                thread::sleep(Duration::from_millis(2));
            } else {
                if locked_pos.is_some() {
                    associate(1);
                    locked_pos = None;
                }
                thread::sleep(Duration::from_millis(5));
            }
        }
    });
}