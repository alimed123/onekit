use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};

use chrono::Local;
use tauri::{AppHandle, Manager};

use crate::clipboard_store::content_hash;
use crate::platform;
use crate::snippets::{self, find_trigger, substitute};
use crate::AppState;

static PAUSED: AtomicBool = AtomicBool::new(false);
static APP: OnceLock<AppHandle> = OnceLock::new();
static BUFFER: Mutex<String> = Mutex::new(String::new());

pub fn paused() -> bool {
    PAUSED.load(Ordering::SeqCst)
}

pub fn set_paused(paused: bool) {
    PAUSED.store(paused, Ordering::SeqCst);
}

pub fn install(app: &AppHandle, paused: bool) {
    set_paused(paused);
    let _ = APP.set(app.clone());
    start_hook();
}

fn start_hook() {
    #[cfg(windows)]
    {
        std::thread::spawn(|| unsafe {
            use windows_sys::Win32::UI::WindowsAndMessaging::{
                CallNextHookEx, DispatchMessageW, GetMessageW, SetWindowsHookExW, UnhookWindowsHookEx,
                WH_KEYBOARD_LL, MSG,
            };
            let hook = SetWindowsHookExW(WH_KEYBOARD_LL, Some(hook_proc), std::ptr::null_mut(), 0);
            if hook.is_null() {
                return;
            }
            let mut message: MSG = std::mem::zeroed();
            while GetMessageW(&mut message, std::ptr::null_mut(), 0, 0) > 0 {
                DispatchMessageW(&message);
            }
            UnhookWindowsHookEx(hook);
        });
    }
}

#[cfg(windows)]
unsafe extern "system" fn hook_proc(
    code: i32,
    wparam: windows_sys::Win32::Foundation::WPARAM,
    lparam: windows_sys::Win32::Foundation::LPARAM,
) -> windows_sys::Win32::Foundation::LRESULT {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CallNextHookEx, KBDLLHOOKSTRUCT, LLKHF_INJECTED, LLKHF_UP, WM_KEYDOWN, WM_SYSKEYDOWN,
    };
    if code >= 0 {
        let down = wparam == WM_KEYDOWN as usize || wparam == WM_SYSKEYDOWN as usize;
        if down {
            let info = &*(lparam as *const KBDLLHOOKSTRUCT);
            if info.flags & LLKHF_INJECTED == 0 {
                on_key(info.vkCode, info.scanCode);
            }
        }
    }
    CallNextHookEx(std::ptr::null_mut(), code, wparam, lparam)
}

#[cfg(windows)]
fn on_key(vk: u32, scan: u32) {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
        GetKeyboardState, ToUnicode, VK_BACK, VK_CONTROL, VK_ESCAPE, VK_LCONTROL, VK_LMENU, VK_LWIN,
        VK_MENU, VK_RCONTROL, VK_RETURN, VK_RMENU, VK_RWIN, VK_TAB,
    };
    if paused() || platform::expander_should_skip() {
        if let Ok(mut buffer) = BUFFER.lock() {
            buffer.clear();
        }
        return;
    }
    let mut state = [0u8; 256];
    unsafe {
        let _ = GetKeyboardState(state.as_mut_ptr());
    }
    let held = |key: u16| state.get(key as usize).copied().unwrap_or(0) & 0x80 != 0;
    let command = held(VK_CONTROL) || held(VK_LCONTROL) || held(VK_RCONTROL) || held(VK_MENU) || held(VK_LMENU) || held(VK_RMENU) || held(VK_LWIN) || held(VK_RWIN);
    let mut buffer = match BUFFER.lock() {
        Ok(guard) => guard,
        Err(poison) => poison.into_inner(),
    };
    if command || vk == VK_ESCAPE as u32 || vk == VK_RETURN as u32 || vk == VK_TAB as u32 || matches!(vk, 0x25..=0x28) {
        buffer.clear();
        return;
    }
    if vk == VK_BACK as u32 {
        buffer.pop();
        return;
    }
    let mut encoded = [0u16; 8];
    let written = unsafe {
        ToUnicode(
            vk,
            scan,
            state.as_ptr(),
            encoded.as_mut_ptr(),
            encoded.len() as i32,
            0,
        )
    };
    if written <= 0 {
        return;
    }
    let piece = String::from_utf16_lossy(&encoded[..written as usize]);
    buffer.push_str(&piece);
    if buffer.chars().count() > 64 {
        let extra = buffer.chars().count() - 64;
        *buffer = buffer.chars().skip(extra).collect();
    }
    let snapshot = buffer.clone();
    drop(buffer);
    consider(&snapshot);
}

#[cfg_attr(not(windows), allow(dead_code))]
fn consider(buffer: &str) {
    if paused() {
        return;
    }
    let Some(app) = APP.get() else {
        return;
    };
    if platform::expander_should_skip() {
        return;
    }
    let state = app.state::<AppState>();
    let Ok(conn) = state.db.try_lock() else {
        return;
    };
    let Ok(true) = crate::license::unlocked(&conn) else {
        return;
    };
    let Ok(rules) = snippets::rules(&conn) else {
        return;
    };
    let Some(rule) = find_trigger(buffer, &rules) else {
        return;
    };
    let trigger = rule.trigger.clone();
    let template = rule.replacement.clone();
    drop(conn);
    let clipboard = platform::clipboard_text().unwrap_or_default();
    let now = Local::now();
    let expansion = substitute(
        &template,
        &now.format("%Y-%m-%d").to_string(),
        &now.format("%H:%M").to_string(),
        &clipboard,
    );
    if let Ok(mut ignore) = state.clipboard_ignore.lock() {
        *ignore = Some(content_hash("text", expansion.text.as_bytes()));
    }
    if platform::write_text(&expansion.text).is_err() {
        return;
    }
    if let Ok(mut buffer) = BUFFER.lock() {
        buffer.clear();
    }
    let backs = trigger.chars().count();
    let left = expansion
        .cursor
        .map(|index| expansion.text.chars().count().saturating_sub(index))
        .unwrap_or(0);
    std::thread::spawn(move || platform::replace_typed_text(backs, left));
}
