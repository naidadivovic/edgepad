use libloading::{Library, Symbol};
use std::ffi::c_void;

#[repr(C)]
struct Point {
    x: f32,
    y: f32,
}

#[repr(C)]
struct Touch {
    frame: i32,
    timestamp: f64,
    identifier: i32,
    state: i32,
    finger_id: i32,
    hand_id: i32,
    position: Point,
    velocity: Point,
    rest: [u8; 48],
}

type Callback = extern "C" fn(*mut c_void, *const Touch, i32, f64, i32) -> i32;

extern "C" fn on_touch(_dev: *mut c_void, data: *const Touch, count: i32, _time: f64, _frame: i32) -> i32 {
    if data.is_null() || count <= 0 {
        return 0;
    }
    let touches = unsafe { std::slice::from_raw_parts(data, count as usize) };
    for t in touches {
        println!("x: {:.2}  y: {:.2}", t.position.x, t.position.y);
    }
    0
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let path = "/System/Library/PrivateFrameworks/MultitouchSupport.framework/MultitouchSupport";

    unsafe {
        let lib = Library::new(path)?;
        let create: Symbol<unsafe extern "C" fn() -> *mut c_void> = lib.get(b"MTDeviceCreateDefault")?;
        let register: Symbol<unsafe extern "C" fn(*mut c_void, Callback)> =
            lib.get(b"MTRegisterContactFrameCallback")?;
        let start: Symbol<unsafe extern "C" fn(*mut c_void, i32)> = lib.get(b"MTDeviceStart")?;

        let device = create();
        if device.is_null() {
            return Err("Touchpad nije pronađen".into());
        }
        register(device, on_touch);
        start(device, 0);

        println!("Pomjeraj prst po touchpadu (Ctrl+C za izlaz)");
        loop {
            std::thread::park();
        }
    }
}