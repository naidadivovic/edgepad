use libloading::{Library, Symbol};

pub fn change(steps: i32) -> Result<(), Box<dyn std::error::Error>> {
    unsafe {
        let cg = Library::new("/System/Library/Frameworks/CoreGraphics.framework/CoreGraphics")?;
        let ds = Library::new("/System/Library/PrivateFrameworks/DisplayServices.framework/DisplayServices")?;

        let main_display: Symbol<unsafe extern "C" fn() -> u32> = cg.get(b"CGMainDisplayID")?;
        let get: Symbol<unsafe extern "C" fn(u32, *mut f32) -> i32> =
            ds.get(b"DisplayServicesGetBrightness")?;
        let set: Symbol<unsafe extern "C" fn(u32, f32) -> i32> =
            ds.get(b"DisplayServicesSetBrightness")?;

        let display = main_display();
        let mut level = 0.0;
        if get(display, &mut level) != 0 {
            return Err("ne mogu pročitati osvjetljenje".into());
        }
        let level = (level + steps as f32 * 0.0625).clamp(0.0, 1.0);
        if set(display, level) != 0 {
            return Err("ne mogu postaviti osvjetljenje".into());
        }
    }
    Ok(())
}