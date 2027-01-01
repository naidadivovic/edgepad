use crate::gesture::{Edge, Recognizer};
use std::mem::size_of;
use std::sync::Mutex;
use windows::core::w;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, VIRTUAL_KEY,
    VK_LEFT, VK_MENU, VK_RIGHT, VK_SHIFT, VK_TAB, VK_VOLUME_DOWN, VK_VOLUME_UP,
};
use windows::Win32::UI::Input::{
    GetRawInputData, RegisterRawInputDevices, HRAWINPUT, RAWINPUT, RAWINPUTDEVICE,
    RAWINPUTHEADER, RIDEV_INPUTSINK, RID_INPUT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, GetMessageW, RegisterClassW,
    TranslateMessage, HWND_MESSAGE, MSG, WM_INPUT, WNDCLASSW,
};

// Globalni Recognizer dostupan unutar Win32 window procedure callbacka
static RECOGNIZER: Mutex<Recognizer> = Mutex::new(Recognizer::new());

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
            // Na Windowsu svjetlina ekrana ide preko WMI (WmiMonitorBrightnessMethods) ili DDC/CI.
            println!("EdgePad (Windows): brightness step {steps}");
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
                // Ovdje će se u narednom koraku parsirati raw HID Precision Touchpad paket
                // (raw.data.hid) u normalizovani (id, x, y) i proslijediti u RECOGNIZER.
                let _ = raw;
                if let Ok(mut recognizer) = RECOGNIZER.lock() {
                    if let Some((edge, steps)) = recognizer.update(None) {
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

        // Skriveni message-only prozor za prijem Raw Input događaja u pozadini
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

        // Registracija HID Precision Touchpada (Usage Page 0x0D = Digitizer, Usage 0x05 = Touch Pad)
        let rid = RAWINPUTDEVICE {
            usUsagePage: 0x0D,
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