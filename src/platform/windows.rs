use crate::gesture::{Edge, Recognizer};
use std::collections::HashMap;
use std::ffi::c_void;
use std::mem::size_of;
use std::sync::{Mutex, OnceLock};
use windows::core::w;
use windows::Win32::Devices::HumanInterfaceDevice::{
    HidP_GetCaps, HidP_GetUsageValue, HidP_GetValueCaps, HidP_Input, HIDP_CAPS, HIDP_STATUS_SUCCESS,
    HIDP_VALUE_CAPS, PHIDP_PREPARSED_DATA,
};
use windows::Win32::Foundation::{HANDLE, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, VIRTUAL_KEY,
    VK_LEFT, VK_MENU, VK_RIGHT, VK_SHIFT, VK_TAB, VK_VOLUME_DOWN, VK_VOLUME_UP,
};
use windows::Win32::UI::Input::{
    GetRawInputData, GetRawInputDeviceInfoW, RegisterRawInputDevices, HRAWINPUT, RAWINPUT,
    RAWINPUTDEVICE, RAWINPUTHEADER, RIDEV_INPUTSINK, RIDI_PREPARSEDDATA, RID_INPUT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, GetMessageW, RegisterClassW,
    TranslateMessage, HWND_MESSAGE, MSG, WM_INPUT, WNDCLASSW,
};

// HID Usage Pages i Usages za Windows Precision Touchpad
const USAGE_PAGE_GENERIC: u16 = 0x01;
const USAGE_PAGE_DIGITIZER: u16 = 0x0D;
const USAGE_X: u16 = 0x30;
const USAGE_Y: u16 = 0x31;
const USAGE_CONTACT_COUNT: u16 = 0x54;
const USAGE_CONTACT_ID: u16 = 0x51;

struct DeviceInfo {
    preparsed: Vec<u8>,
    x_min: i32,
    x_max: i32,
    y_min: i32,
    y_max: i32,
}

static RECOGNIZER: Mutex<Recognizer> = Mutex::new(Recognizer::new());
static DEVICES: OnceLock<Mutex<HashMap<isize, DeviceInfo>>> = OnceLock::new();

fn key_input(vk: VIRTUAL_KEY, up: bool) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                wScan: 0,
                dwFlags: if up { KEYEVENTF_KEYUP } else { Default::default() },
                time: 0,
                dwExtraInfo: 0,
            },
        },
    }
}

fn tap_key(vk: VIRTUAL_KEY, times: i32) {
    let count = times.unsigned_abs();
    for _ in 0..count {
        let inputs = [key_input(vk, false), key_input(vk, true)];
        unsafe {
            SendInput(&inputs, size_of::<INPUT>() as i32);
        }
    }
}

fn send_alt_tab(reverse: bool) {
    let mut inputs = Vec::with_capacity(6);
    inputs.push(key_input(VK_MENU, false));
    if reverse {
        inputs.push(key_input(VK_SHIFT, false));
    }
    inputs.push(key_input(VK_TAB, false));
    inputs.push(key_input(VK_TAB, true));
    if reverse {
        inputs.push(key_input(VK_SHIFT, true));
    }
    inputs.push(key_input(VK_MENU, true));

    unsafe {
        SendInput(&inputs, size_of::<INPUT>() as i32);
    }
}

fn change_brightness(steps: i32) {
    let delta = steps * 5;
    // Čita trenutnu svjetlinu preko WMI, doda/oduzme delta (ograničeno na 0..100) i primijeni
    let script = format!(
        "$b = (Get-WmiObject -Namespace root/WMI -Class WmiMonitorBrightness).CurrentBrightness; \
         $next = [Math]::Max(0, [Math]::Min(100, $b + ({delta}))); \
         (Get-WmiObject -Namespace root/WMI -Class WmiMonitorBrightnessMethods).WmiSetBrightness(1, $next)"
    );

    let _ = std::process::Command::new("powershell")
        .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", &script])
        .spawn();
}

fn handle_event(edge: Edge, steps: i32) {
    if steps == 0 {
        return;
    }

    match edge {
        Edge::Right => {
            let vk = if steps > 0 {
                VK_VOLUME_UP
            } else {
                VK_VOLUME_DOWN
            };
            tap_key(vk, steps);
        }
        Edge::Left => {
            change_brightness(steps);
        }
        Edge::Top => {
            send_alt_tab(steps < 0);
        }
        Edge::Bottom => {
            let vk = if steps > 0 { VK_RIGHT } else { VK_LEFT };
            tap_key(vk, steps);
        }
    }
}

unsafe fn load_device_info(device: HANDLE) -> Option<DeviceInfo> {
    let mut size: u32 = 0;
    let res = unsafe { GetRawInputDeviceInfoW(device, RIDI_PREPARSEDDATA, None, &mut size) };
    if res == u32::MAX || size == 0 {
        return None;
    }

    let mut preparsed = vec![0u8; size as usize];
    let res = unsafe {
        GetRawInputDeviceInfoW(
            device,
            RIDI_PREPARSEDDATA,
            Some(preparsed.as_mut_ptr() as *mut c_void),
            &mut size,
        )
    };
    if res == u32::MAX {
        return None;
    }

    let pp = PHIDP_PREPARSED_DATA(preparsed.as_mut_ptr() as isize);
    let mut caps = HIDP_CAPS::default();
    if unsafe { HidP_GetCaps(pp, &mut caps) } != HIDP_STATUS_SUCCESS {
        return None;
    }

    let mut value_caps_len = caps.NumberInputValueCaps;
    let mut value_caps = vec![HIDP_VALUE_CAPS::default(); value_caps_len as usize];
    if value_caps_len > 0 {
        let status = unsafe {
            HidP_GetValueCaps(
                HidP_Input,
                value_caps.as_mut_ptr(),
                &mut value_caps_len,
                pp,
            )
        };
        if status != HIDP_STATUS_SUCCESS {
            return None;
        }
    }

    let mut x_min = 0;
    let mut x_max = 1;
    let mut y_min = 0;
    let mut y_max = 1;

    for vc in &value_caps {
        if vc.UsagePage == USAGE_PAGE_GENERIC {
            let usage = unsafe { vc.Anonymous.NotRange.Usage };
            if usage == USAGE_X {
                x_min = vc.LogicalMin;
                x_max = vc.LogicalMax;
            } else if usage == USAGE_Y {
                y_min = vc.LogicalMin;
                y_max = vc.LogicalMax;
            }
        }
    }

    if x_max <= x_min {
        x_max = x_min + 1;
    }
    if y_max <= y_min {
        y_max = y_min + 1;
    }

    Some(DeviceInfo {
        preparsed,
        x_min,
        x_max,
        y_min,
        y_max,
    })
}

unsafe fn parse_touch_report(device: HANDLE, raw: &RAWINPUT) -> Option<(i32, f32, f32)> {
    let devices_mutex = DEVICES.get_or_init(|| Mutex::new(HashMap::new()));
    let mut devices = devices_mutex.lock().ok()?;

    let key = device.0 as isize;
    if !devices.contains_key(&key) {
        if let Some(info) = unsafe { load_device_info(device) } {
            devices.insert(key, info);
        } else {
            return None;
        }
    }

    let info = devices.get_mut(&key)?;
    let pp = PHIDP_PREPARSED_DATA(info.preparsed.as_mut_ptr() as isize);

    let hid = unsafe { &raw.data.hid };
    if hid.dwSizeHid == 0 || hid.dwCount == 0 {
        return None;
    }

    let report_len = (hid.dwSizeHid * hid.dwCount) as usize;
    let report = unsafe { std::slice::from_raw_parts(hid.bRawData.as_ptr(), report_len) };

    let mut contact_count: u32 = 0;
    let _ = unsafe {
        HidP_GetUsageValue(
            HidP_Input,
            USAGE_PAGE_DIGITIZER,
            0,
            USAGE_CONTACT_COUNT,
            &mut contact_count,
            pp,
            report,
        )
    };

    // Podržavamo samo gest sa jednim prstom
    if contact_count != 1 {
        return None;
    }

    let mut contact_id: u32 = 0;
    let _ = unsafe {
        HidP_GetUsageValue(
            HidP_Input,
            USAGE_PAGE_DIGITIZER,
            0,
            USAGE_CONTACT_ID,
            &mut contact_id,
            pp,
            report,
        )
    };

    let mut x_raw: u32 = 0;
    let mut y_raw: u32 = 0;

    let x_ok = unsafe {
        HidP_GetUsageValue(
            HidP_Input,
            USAGE_PAGE_GENERIC,
            0,
            USAGE_X,
            &mut x_raw,
            pp,
            report,
        )
    } == HIDP_STATUS_SUCCESS;

    let y_ok = unsafe {
        HidP_GetUsageValue(
            HidP_Input,
            USAGE_PAGE_GENERIC,
            0,
            USAGE_Y,
            &mut y_raw,
            pp,
            report,
        )
    } == HIDP_STATUS_SUCCESS;

    if !x_ok || !y_ok {
        return None;
    }

    let x = ((x_raw as i32 - info.x_min) as f32 / (info.x_max - info.x_min) as f32).clamp(0.0, 1.0);
    let y = ((y_raw as i32 - info.y_min) as f32 / (info.y_max - info.y_min) as f32).clamp(0.0, 1.0);

    Some((contact_id as i32, x, y))
}

unsafe extern "system" fn wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if msg == WM_INPUT {
        let hraw = HRAWINPUT(lparam.0 as *mut _);
        let mut size: u32 = 0;

        unsafe {
            GetRawInputData(
                hraw,
                RID_INPUT,
                None,
                &mut size,
                size_of::<RAWINPUTHEADER>() as u32,
            );
        }

        if size > 0 {
            let mut buffer = vec![0u8; size as usize];
            let read = unsafe {
                GetRawInputData(
                    hraw,
                    RID_INPUT,
                    Some(buffer.as_mut_ptr() as *mut _),
                    &mut size,
                    size_of::<RAWINPUTHEADER>() as u32,
                )
            };

            if read == size {
                let raw = unsafe { &*(buffer.as_ptr() as *const RAWINPUT) };
                let finger = unsafe { parse_touch_report(raw.header.hDevice, raw) };

                if let Ok(mut recognizer) = RECOGNIZER.lock() {
                    if let Some((edge, steps)) = recognizer.update(finger) {
                        handle_event(edge, steps);
                    }
                }
            }
        }
        return LRESULT(0);
    }

    unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
}

pub fn run() -> Result<(), Box<dyn std::error::Error>> {
    unsafe {
        let hinstance = GetModuleHandleW(None)?;
        let class_name = w!("EdgePadRawInput");

        let wc = WNDCLASSW {
            lpfnWndProc: Some(wnd_proc),
            hInstance: hinstance.into(),
            lpszClassName: class_name,
            ..Default::default()
        };
        RegisterClassW(&wc);

        let hwnd = CreateWindowExW(
            Default::default(),
            class_name,
            w!("EdgePad"),
            Default::default(),
            0,
            0,
            0,
            0,
            HWND_MESSAGE,
            None,
            hinstance,
            None,
        )?;

        let rid = RAWINPUTDEVICE {
            usUsagePage: USAGE_PAGE_DIGITIZER,
            usUsage: 0x05,
            dwFlags: RIDEV_INPUTSINK,
            hwndTarget: hwnd,
        };
        RegisterRawInputDevices(&[rid], size_of::<RAWINPUTDEVICE>() as u32)?;

        println!("EdgePad (Windows) radi (Ctrl+C za izlaz)");

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).into() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
    }

    Ok(())
}