use crate::gesture::{Edge, Recognizer};
use evdev::{AbsoluteAxisType, Device, InputEventKind, Synchronization};
use std::process::Command;

fn run_cmd(prog: &str, args: &[&str]) -> Result<(), Box<dyn std::error::Error>> {
    let status = Command::new(prog).args(args).status()?;
    if !status.success() {
        return Err(format!("{prog} izašao sa statusom {status}").into());
    }
    Ok(())
}

fn find_touchpad() -> Result<Device, Box<dyn std::error::Error>> {
    for entry in std::fs::read_dir("/dev/input")? {
        let path = entry?.path();
        if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
            if !name.starts_with("event") {
                continue;
            }
        }
        if let Ok(device) = Device::open(&path) {
            if let Some(axes) = device.supported_absolute_axes() {
                if axes.contains(AbsoluteAxisType::ABS_MT_POSITION_X)
                    && axes.contains(AbsoluteAxisType::ABS_MT_POSITION_Y)
                {
                    println!("Pronađen touchpad: {:?} ({})", device.name(), path.display());
                    return Ok(device);
                }
            }
        }
    }
    Err("Touchpad nije pronađen u /dev/input (provjeri dozvole / grupu 'input').".into())
}

fn handle_event(edge: Edge, steps: i32) -> Result<(), Box<dyn std::error::Error>> {
    if steps == 0 {
        return Ok(());
    }

    match edge {
        Edge::Right => {
            let delta = format!("{:+}%", steps * 5);
            run_cmd("pactl", &["set-sink-volume", "@DEFAULT_SINK@", &delta])
        }
        Edge::Left => {
            let delta = if steps > 0 {
                format!("+{}%", steps * 5)
            } else {
                format!("{}%-", steps.abs() * 5)
            };
            run_cmd("brightnessctl", &["set", &delta])
        }
        Edge::Top => {
            // Na X11: xdotool; za Wayland se može zamijeniti sa ydotool
            run_cmd("xdotool", &["key", "alt+Tab"])
        }
        Edge::Bottom => {
            let key = if steps > 0 { "Right" } else { "Left" };
            for _ in 0..steps.abs() {
                run_cmd("xdotool", &["key", key])?;
            }
            Ok(())
        }
    }
}

pub fn run() -> Result<(), Box<dyn std::error::Error>> {
    let mut device = find_touchpad()?;

    let abs_state = device.get_abs_state()?;
    let x_info = abs_state[AbsoluteAxisType::ABS_MT_POSITION_X.0 as usize];
    let y_info = abs_state[AbsoluteAxisType::ABS_MT_POSITION_Y.0 as usize];

    let x_min = x_info.minimum as f32;
    let x_span = (x_info.maximum - x_info.minimum).max(1) as f32;
    let y_min = y_info.minimum as f32;
    let y_span = (y_info.maximum - y_info.minimum).max(1) as f32;

    let mut recognizer = Recognizer::new();
    let mut x = 0.5f32;
    let mut y = 0.5f32;
    let mut tracking_id: i32 = -1;

    println!("EdgePad (Linux) radi (Ctrl+C za izlaz)");

    loop {
        for ev in device.fetch_events()? {
            match ev.kind() {
                InputEventKind::AbsAxis(AbsoluteAxisType::ABS_MT_TRACKING_ID) => {
                    tracking_id = ev.value();
                }
                InputEventKind::AbsAxis(AbsoluteAxisType::ABS_MT_POSITION_X) => {
                    x = (ev.value() as f32 - x_min) / x_span;
                }
                InputEventKind::AbsAxis(AbsoluteAxisType::ABS_MT_POSITION_Y) => {
                    // Linux Y osa je od vrha (0) ka dnu (max), okrećemo je da odgovara macOS-u
                    y = 1.0 - (ev.value() as f32 - y_min) / y_span;
                }
                InputEventKind::Synchronization(Synchronization::SYN_REPORT) => {
                    let finger = if tracking_id >= 0 {
                        Some((tracking_id, x, y))
                    } else {
                        None
                    };
                    if let Some((edge, steps)) = recognizer.update(finger) {
                        if let Err(e) = handle_event(edge, steps) {
                            eprintln!("Greška: {e}");
                        }
                    }
                }
                _ => {}
            }
        }
    }
}