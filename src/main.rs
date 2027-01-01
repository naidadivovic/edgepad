mod gesture;
mod platform;

#[cfg(target_os = "macos")]
mod brightness;
#[cfg(target_os = "macos")]
mod cursor;
#[cfg(target_os = "macos")]
mod media;
#[cfg(target_os = "macos")]
mod seek;
#[cfg(target_os = "macos")]
mod switcher;

#[cfg(target_os = "linux")]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    platform::linux::run()
}

#[cfg(target_os = "windows")]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    platform::windows::run()
}

#[cfg(target_os = "macos")]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    use gesture::{Edge, Recognizer};
    use libloading::{Library, Symbol};
    use std::ffi::c_void;
    use std::process::Command;
    use std::sync::atomic::Ordering;
    use std::sync::mpsc::{self, Sender};
    use std::sync::{Mutex, OnceLock};

    #[repr(C)]
    struct Point {
        x: f32,
        y: f32,
    }

    // Raspored polja mora odgovarati Appleovoj strukturi (96 bajtova)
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

    static RECOGNIZER: Mutex<Recognizer> = Mutex::new(Recognizer::new());
    static EVENTS: OnceLock<Sender<(Edge, i32)>> = OnceLock::new();

    extern "C" fn on_touch(
        _dev: *mut c_void,
        data: *const Touch,
        count: i32,
        _time: f64,
        _frame: i32,
    ) -> i32 {
        let touches = if data.is_null() || count <= 0 {
            &[]
        } else {
            unsafe { std::slice::from_raw_parts(data, count as usize) }
        };

        // Stanja 3 i 4 znače da prst dodiruje touchpad
        let mut down = touches.iter().filter(|t| t.state == 3 || t.state == 4);
        let finger = match (down.next(), down.next()) {
            (Some(t), None) => Some((t.identifier, t.position.x, t.position.y)),
            _ => None,
        };

        if let Ok(mut recognizer) = RECOGNIZER.lock() {
            let event = recognizer.update(finger);
            cursor::BLOCK.store(recognizer.is_on_edge(), Ordering::Relaxed);
            if let (Some(event), Some(tx)) = (event, EVENTS.get()) {
                let _ = tx.send(event);
            }
        }
        0
    }

    #[allow(dead_code)]
    fn change_volume(steps: i32) {
        let script = format!(
            "set volume output volume ((output volume of (get volume settings)) + {})",
            steps * 6
        );
        if let Err(e) = Command::new("osascript").args(["-e", &script]).status() {
            eprintln!("Greška pri promjeni glasnoće: {e}");
        }
    }

    let path = "/System/Library/PrivateFrameworks/MultitouchSupport.framework/MultitouchSupport";
    let (tx, rx) = mpsc::channel();
    EVENTS.set(tx).expect("kanal je već postavljen");

    unsafe {
        let lib = Library::new(path)?;
        let create: Symbol<unsafe extern "C" fn() -> *mut c_void> =
            lib.get(b"MTDeviceCreateDefault")?;
        let register: Symbol<unsafe extern "C" fn(*mut c_void, Callback)> =
            lib.get(b"MTRegisterContactFrameCallback")?;
        let start: Symbol<unsafe extern "C" fn(*mut c_void, i32)> = lib.get(b"MTDeviceStart")?;

        let device = create();
        if device.is_null() {
            return Err("Touchpad nije pronađen".into());
        }
        cursor::start();
        register(device, on_touch);
        start(device, 0);

        println!("EdgePad radi (Ctrl+C za izlaz)");
        for (edge, steps) in rx {
            let result: Result<(), Box<dyn std::error::Error>> = match (edge, steps) {
                (Edge::Top, 0) => switcher::release().map_err(Into::into),
                (_, 0) => Ok(()),
                (Edge::Right, _) => {
                    let key = if steps > 0 {
                        media::SOUND_UP
                    } else {
                        media::SOUND_DOWN
                    };
                    media::send(key, steps).map_err(Into::into)
                }
                (Edge::Left, _) => {
                    let key = if steps > 0 {
                        media::BRIGHTNESS_UP
                    } else {
                        media::BRIGHTNESS_DOWN
                    };
                    media::send(key, steps).map_err(Into::into)
                }
                (Edge::Top, _) => switcher::step(steps).map_err(Into::into),
                (Edge::Bottom, _) => seek::change(steps),
            };
            if let Err(e) = result {
                eprintln!("Greška: {e}");
            }
        }
    }
    Ok(())
}