//! Global hotkeys that work system-wide, even when RustCord isn't focused.
//! Uses Windows RegisterHotKey API to register hotkeys that work in games
//! and other apps. Based on Discord's implementation.
//!
//! Registered hotkeys:
//! - Ctrl+Shift+M: Toggle self mute
//! - Ctrl+Shift+D: Toggle self deafen
//! - Ctrl+Shift+Up: Increase output volume
//! - Ctrl+Shift+Down: Decrease output volume
//! - Ctrl+Shift+S: Toggle push-to-talk

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{RegisterHotKey, MOD_CONTROL, MOD_SHIFT, MOD_NOREPEAT};
use windows_sys::Win32::UI::WindowsAndMessaging::{UnregisterHotKey, WM_HOTKEY};

/// Hotkey identifiers (must be unique for UnregisterHotKey)
const HOTKEY_MUTE: isize = 1;
const HOTKEY_DEAFEN: isize = 2;
const HOTKEY_VOLUME_UP: isize = 3;
const HOTKEY_VOLUME_DOWN: isize = 4;
const HOTKEY_PTT: isize = 5;

/// Whether global hotkeys are currently registered
static GLOBAL_HOTKEYS_REGISTERED: AtomicBool = AtomicBool::new(false);

/// The HWND to register hotkeys with (set by the app)
static HWND: std::sync::OnceLock<isize> = OnceLock::new();

/// Channel sender for hotkey events (set by the app on Windows)
static HOTKEY_SENDER: std::sync::OnceLock<std::sync::mpsc::Sender<GlobalHotkey>> = OnceLock::new();

/// Register all global hotkeys for the given window handle and sender.
#[cfg(windows)]
pub fn register_all(hwnd: isize, sender: std::sync::mpsc::Sender<GlobalHotkey>) -> bool {
    // Already registered
    if GLOBAL_HOTKEYS_REGISTERED.load(Ordering::Acquire) {
        return true;
    }

    HWND.set(hwnd).ok();
    HOTKEY_SENDER.set(sender).ok();

    // Register Ctrl+Shift+M for mute
    // MOD_CONTROL | MOD_SHIFT = Ctrl+Shift, MOD_NOREPEAT = don't repeat while held
    let success = unsafe {
        RegisterHotKey(
            hwnd as *mut std::ffi::c_void,
            HOTKEY_MUTE,
            MOD_CONTROL | MOD_SHIFT | MOD_NOREPEAT,
            'M' as i32,
        ) != 0
    };

    if !success {
        return false;
    }

    // Register Ctrl+Shift+D for deafen
    if unsafe { RegisterHotKey(hwnd as *mut std::ffi::c_void, HOTKEY_DEAFEN, MOD_CONTROL | MOD_SHIFT | MOD_NOREPEAT, 'D' as i32) } == 0 {
        unregister_all();
        return false;
    }

    // Register Ctrl+Shift+Up for volume up
    if unsafe { RegisterHotKey(hwnd as *mut std::ffi::c_void, HOTKEY_VOLUME_UP, MOD_CONTROL | MOD_SHIFT | MOD_NOREPEAT, 0x26) } == 0 { // VK_UP = 0x26
        unregister_all();
        return false;
    }

    // Register Ctrl+Shift+Down for volume down
    if unsafe { RegisterHotKey(hwnd as *mut std::ffi::c_void, HOTKEY_VOLUME_DOWN, MOD_CONTROL | MOD_SHIFT | MOD_NOREPEAT, 0x28) } == 0 { // VK_DOWN = 0x28
        unregister_all();
        return false;
    }

    GLOBAL_HOTKEYS_REGISTERED.store(true, Ordering::Release);
    true
}

/// Unregister all global hotkeys.
#[cfg(windows)]
pub fn unregister_all() {
    if let Some(hwnd) = HWND.get() {
        unsafe {
            UnregisterHotKey(*hwnd as *mut std::ffi::c_void, HOTKEY_MUTE);
            UnregisterHotKey(*hwnd as *mut std::ffi::c_void, HOTKEY_DEAFEN);
            UnregisterHotKey(*hwnd as *mut std::ffi::c_void, HOTKEY_VOLUME_UP);
            UnregisterHotKey(*hwnd as *mut std::ffi::c_void, HOTKEY_VOLUME_DOWN);
            UnregisterHotKey(*hwnd as *mut std::ffi::c_void, HOTKEY_PTT);
        }
    }
    GLOBAL_HOTKEYS_REGISTERED.store(false, Ordering::Release);
    HWND.take();
    HOTKEY_SENDER.take();
}

/// Check if global hotkeys are registered.
pub fn is_registered() -> bool {
    GLOBAL_HOTKEYS_REGISTERED.load(Ordering::Acquire)
}

/// Handle a WM_HOTKEY message. Returns true if the message was handled.
#[cfg(windows)]
pub fn handle_hotkey(msg: u32, wparam: isize) -> bool {
    if msg != WM_HOTKEY {
        return false;
    }

    let hotkey = match wparam {
        HOTKEY_MUTE => GlobalHotkey::Mute,
        HOTKEY_DEAFEN => GlobalHotkey::Deafen,
        HOTKEY_VOLUME_UP => GlobalHotkey::VolumeUp,
        HOTKEY_VOLUME_DOWN => GlobalHotkey::VolumeDown,
        HOTKEY_PTT => GlobalHotkey::PushToTalk,
        _ => return false,
    };

    // Send to the app through the channel
    if let Some(sender) = HOTKEY_SENDER.get() {
        let _ = sender.send(hotkey);
    }
    true
}

#[cfg(not(windows))]
pub fn register_all(_hwnd: isize, _sender: std::sync::mpsc::Sender<GlobalHotkey>) -> bool {
    false
}

#[cfg(not(windows))]
pub fn unregister_all() {}

#[cfg(not(windows))]
pub fn is_registered() -> bool {
    false
}

#[cfg(not(windows))]
pub fn handle_hotkey(_msg: u32, _wparam: isize) -> bool {
    false
}

/// Global hotkey types that can be registered system-wide
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg(windows)]
pub enum GlobalHotkey {
    Mute,
    Deafen,
    VolumeUp,
    VolumeDown,
    PushToTalk,
}