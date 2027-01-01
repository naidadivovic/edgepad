use libloading::{Library, Symbol};
use objc2::encode::{Encode, Encoding, RefEncode};
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{class, msg_send, msg_send_id};
use objc2_app_kit::{NSEvent, NSEventModifierFlags, NSEventType};
use objc2_foundation::NSPoint;
use std::ffi::c_void;
use std::{thread, time::Duration};

pub const SOUND_UP: isize = 0;
pub const SOUND_DOWN: isize = 1;
pub const BRIGHTNESS_UP: isize = 2;
pub const BRIGHTNESS_DOWN: isize = 3;

#[repr(C)]
struct __CGEvent {
    _private: [u8; 0],
}

unsafe impl RefEncode for __CGEvent {
    const ENCODING_REF: Encoding = Encoding::Pointer(&Encoding::Struct("__CGEvent", &[]));
}

fn press_once(key: isize, down: bool) -> Result<(), libloading::Error> {
    let flags_val: usize = if down { 0xa00 } else { 0xb00 };
    let data1: isize = (key << 16) | (flags_val as isize);

    unsafe {
        let cls = class!(NSEvent);
        let ns_event: Option<Retained<NSEvent>> = msg_send_id![
            cls,
            otherEventWithType: NSEventType::SystemDefined,
            location: NSPoint::new(0.0, 0.0),
            modifierFlags: NSEventModifierFlags::from_bits_retain(flags_val),
            timestamp: 0.0f64,
            windowNumber: 0isize,
            context: std::ptr::null::<AnyObject>(),
            subtype: 8i16, // NX_SUBTYPE_AUX_CONTROL_BUTTONS
            data1: data1,
            data2: -1isize
        ];

        let Some(ns_event) = ns_event else {
            return Ok(());
        };

        let cg_event: *mut __CGEvent = msg_send![&*ns_event, CGEvent];
        if !cg_event.is_null() {
            let cg = Library::new("/System/Library/Frameworks/CoreGraphics.framework/CoreGraphics")?;
            let post: Symbol<unsafe extern "C" fn(u32, *mut c_void)> = cg.get(b"CGEventPost")?;
            post(0, cg_event.cast::<c_void>());
        }
    }
    Ok(())
}

pub fn send(key: isize, count: i32) -> Result<(), libloading::Error> {
    for _ in 0..count.abs() {
        press_once(key, true)?;
        press_once(key, false)?;
        thread::sleep(Duration::from_millis(10));
    }
    Ok(())
}