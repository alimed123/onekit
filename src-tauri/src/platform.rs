use std::sync::atomic::{AtomicIsize, Ordering};

use image::RgbaImage;

use crate::clipboard_store::{self, content_hash};

#[derive(Debug)]
pub struct Probe {
    pub generation: u64,
    pub skipped: bool,
    pub text: Option<String>,
    pub image: Option<RgbaImage>,
    pub hash: String,
}

pub fn probe() -> Option<Probe> {
    let (formats, owner, generation) = clipboard_meta();
    if clipboard_store::should_skip(&formats, owner.as_deref()) {
        return Some(Probe {
            generation,
            skipped: true,
            text: None,
            image: None,
            hash: String::new(),
        });
    }
    let mut clipboard = arboard::Clipboard::new().ok()?;
    if let Ok(text) = clipboard.get_text() {
        let text = text.replace('\0', "");
        if !text.trim().is_empty() && text.len() <= 1_000_000 {
            return Some(Probe {
                generation,
                skipped: false,
                hash: content_hash("text", text.as_bytes()),
                text: Some(text),
                image: None,
            });
        }
    }
    if let Ok(image) = clipboard.get_image() {
        if image.width == 0 || image.height == 0 || image.width > 20_000 || image.height > 20_000 {
            return None;
        }
        let width = image.width as u32;
        let height = image.height as u32;
        let mut buffer = RgbaImage::from_raw(width, height, image.bytes.into_owned())?;
        if width as u64 * height as u64 > 8_000_000 {
            let scale = (8_000_000 as f64 / (width as f64 * height as f64)).sqrt();
            let next_w = ((width as f64) * scale).max(1.0) as u32;
            let next_h = ((height as f64) * scale).max(1.0) as u32;
            buffer = image::imageops::resize(
                &buffer,
                next_w,
                next_h,
                image::imageops::FilterType::Triangle,
            );
        }
        let hash = content_hash("image", buffer.as_raw());
        return Some(Probe {
            generation,
            skipped: false,
            text: None,
            hash,
            image: Some(buffer),
        });
    }
    None
}

pub fn write_text(text: &str) -> Result<(), String> {
    let mut clipboard = arboard::Clipboard::new().map_err(|err| err.to_string())?;
    clipboard.set_text(text).map_err(|err| err.to_string())
}

pub fn write_image(image: &RgbaImage) -> Result<(), String> {
    let mut clipboard = arboard::Clipboard::new().map_err(|err| err.to_string())?;
    clipboard
        .set_image(arboard::ImageData {
            width: image.width() as usize,
            height: image.height() as usize,
            bytes: std::borrow::Cow::Owned(image.as_raw().clone()),
        })
        .map_err(|err| err.to_string())
}

pub fn clipboard_text() -> Option<String> {
    let mut clipboard = arboard::Clipboard::new().ok()?;
    clipboard.get_text().ok().map(|text| text.replace('\0', ""))
}

pub fn clipboard_image() -> Result<RgbaImage, String> {
    let mut clipboard = arboard::Clipboard::new().map_err(|err| err.to_string())?;
    let image = clipboard
        .get_image()
        .map_err(|_| "The clipboard does not have an image.".to_string())?;
    RgbaImage::from_raw(
        image.width as u32,
        image.height as u32,
        image.bytes.into_owned(),
    )
    .ok_or_else(|| "The clipboard image could not be read.".to_string())
}

pub fn open_url(url: &str) -> Result<(), String> {
    let url = url.trim();
    if !(url.starts_with("https://") || url.starts_with("http://")) {
        return Err("That link is not an http address.".into());
    }
    let result = {
        #[cfg(windows)]
        {
            std::process::Command::new("cmd")
                .args(["/C", "start", "", url])
                .spawn()
        }
        #[cfg(target_os = "macos")]
        {
            std::process::Command::new("open").arg(url).spawn()
        }
        #[cfg(all(unix, not(target_os = "macos")))]
        {
            std::process::Command::new("xdg-open").arg(url).spawn()
        }
    };
    result
        .map(|_| ())
        .map_err(|err| format!("Could not open the link: {err}"))
}

/// Skip expansion in OneKit itself, in a password field, and in a window this
/// process cannot inspect (often an elevated window).
pub fn expander_should_skip() -> bool {
    #[cfg(windows)]
    {
        unsafe { skip_expansion_target() }
    }
    #[cfg(target_os = "macos")]
    {
        crate::macos::secure_input() || crate::macos::frontmost_is_onekit()
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        true
    }
}

pub fn replace_typed_text(backspaces: usize, left_arrows: usize) {
    #[cfg(windows)]
    unsafe {
        inject_replacement(backspaces, left_arrows);
    }
    #[cfg(target_os = "macos")]
    {
        crate::macos::replace_typed(backspaces, left_arrows);
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    {
        let _ = (backspaces, left_arrows);
    }
}

pub fn remember_foreground(slot: &AtomicIsize) {
    slot.store(foreground_hwnd(), Ordering::SeqCst);
}

/// Copy is done by the caller. This tries to paste into the window that was
/// focused before the picker opened. It returns false when that window is
/// OneKit itself, when there is no previous window, or when Windows refuses
/// to hand focus back. Elevated apps can still ignore the synthetic Ctrl+V.
pub fn paste_previous(slot: &AtomicIsize) -> bool {
    let hwnd = slot.swap(0, Ordering::SeqCst);
    if hwnd == 0 {
        return false;
    }
    paste_hwnd(hwnd)
}

#[cfg(target_os = "macos")]
fn clipboard_meta() -> (Vec<String>, Option<String>, u64) {
    crate::macos::pasteboard()
}

#[cfg(target_os = "macos")]
fn foreground_hwnd() -> isize {
    crate::macos::frontmost_pid() as isize
}

#[cfg(target_os = "macos")]
fn paste_hwnd(pid: isize) -> bool {
    pid > 0 && crate::macos::paste_into_pid(pid as i32)
}

#[cfg(not(any(windows, target_os = "macos")))]
fn clipboard_meta() -> (Vec<String>, Option<String>, u64) {
    (
        Vec::new(),
        None,
        chrono::Utc::now().timestamp_millis() as u64,
    )
}

#[cfg(not(any(windows, target_os = "macos")))]
fn foreground_hwnd() -> isize {
    0
}

#[cfg(not(any(windows, target_os = "macos")))]
fn paste_hwnd(_hwnd: isize) -> bool {
    false
}

#[cfg(windows)]
fn clipboard_meta() -> (Vec<String>, Option<String>, u64) {
    unsafe { read_clipboard_meta() }
}

#[cfg(windows)]
fn foreground_hwnd() -> isize {
    unsafe { windows_sys::Win32::UI::WindowsAndMessaging::GetForegroundWindow() as isize }
}

#[cfg(windows)]
fn paste_hwnd(hwnd: isize) -> bool {
    unsafe { send_paste(hwnd) }
}

#[cfg(windows)]
unsafe fn read_clipboard_meta() -> (Vec<String>, Option<String>, u64) {
    use windows_sys::Win32::Foundation::FALSE;
    use windows_sys::Win32::System::DataExchange::{
        CloseClipboard, EnumClipboardFormats, GetClipboardFormatNameW, GetClipboardOwner,
        GetClipboardSequenceNumber, OpenClipboard,
    };

    let generation = GetClipboardSequenceNumber() as u64;
    let mut formats = Vec::new();
    let mut owner = None;
    if OpenClipboard(std::ptr::null_mut()) != FALSE {
        let mut format = 0u32;
        loop {
            format = EnumClipboardFormats(format);
            if format == 0 {
                break;
            }
            let mut buf = [0u16; 256];
            let len = GetClipboardFormatNameW(format, buf.as_mut_ptr(), buf.len() as i32);
            if len > 0 {
                formats.push(String::from_utf16_lossy(&buf[..len as usize]));
            }
        }
        let owner_hwnd = GetClipboardOwner();
        CloseClipboard();
        owner = process_name(owner_hwnd);
    }
    (formats, owner, generation)
}

#[cfg(windows)]
unsafe fn process_name(hwnd: windows_sys::Win32::Foundation::HWND) -> Option<String> {
    use std::ffi::OsString;
    use std::os::windows::ffi::OsStringExt;
    use windows_sys::Win32::Foundation::{CloseHandle, FALSE};
    use windows_sys::Win32::System::Threading::{
        GetCurrentProcessId, OpenProcess, QueryFullProcessImageNameW,
        PROCESS_QUERY_LIMITED_INFORMATION,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::GetWindowThreadProcessId;

    if hwnd.is_null() {
        return None;
    }
    let mut pid = 0u32;
    GetWindowThreadProcessId(hwnd, &mut pid);
    if pid == 0 || pid == GetCurrentProcessId() {
        return None;
    }
    let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, FALSE, pid);
    if handle.is_null() {
        return None;
    }
    let mut buf = [0u16; 512];
    let mut size = buf.len() as u32;
    let ok = QueryFullProcessImageNameW(handle, 0, buf.as_mut_ptr(), &mut size);
    CloseHandle(handle);
    if ok == FALSE || size == 0 {
        return None;
    }
    Some(
        OsString::from_wide(&buf[..size as usize])
            .to_string_lossy()
            .into_owned(),
    )
}

#[cfg(windows)]
unsafe fn send_paste(hwnd: isize) -> bool {
    use windows_sys::Win32::Foundation::{FALSE, HWND};
    use windows_sys::Win32::System::Threading::GetCurrentProcessId;
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
        keybd_event, KEYEVENTF_KEYUP, VK_CONTROL,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetWindowThreadProcessId, SetForegroundWindow,
    };

    let hwnd = hwnd as HWND;
    if hwnd.is_null() {
        return false;
    }
    let mut pid = 0u32;
    GetWindowThreadProcessId(hwnd, &mut pid);
    if pid == 0 || pid == GetCurrentProcessId() {
        return false;
    }
    if SetForegroundWindow(hwnd) == FALSE {
        return false;
    }
    std::thread::sleep(std::time::Duration::from_millis(80));
    let control = VK_CONTROL as u8;
    keybd_event(control, 0, 0, 0);
    keybd_event(b'V', 0, 0, 0);
    keybd_event(b'V', 0, KEYEVENTF_KEYUP, 0);
    keybd_event(control, 0, KEYEVENTF_KEYUP, 0);
    true
}

#[cfg(windows)]
unsafe fn skip_expansion_target() -> bool {
    use windows_sys::Win32::Foundation::{CloseHandle, FALSE};
    use windows_sys::Win32::System::Threading::{
        GetCurrentProcessId, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetForegroundWindow, GetGUIThreadInfo, GetWindowLongW, GetWindowThreadProcessId,
        ES_PASSWORD, GUITHREADINFO, GWL_STYLE,
    };

    let hwnd = GetForegroundWindow();
    if hwnd.is_null() {
        return true;
    }
    let mut pid = 0u32;
    let thread = GetWindowThreadProcessId(hwnd, &mut pid);
    if pid == 0 || pid == GetCurrentProcessId() {
        return true;
    }
    let mut info: GUITHREADINFO = std::mem::zeroed();
    info.cbSize = std::mem::size_of::<GUITHREADINFO>() as u32;
    if GetGUIThreadInfo(thread, &mut info) != FALSE && !info.hwndFocus.is_null() {
        let style = GetWindowLongW(info.hwndFocus, GWL_STYLE);
        if style & ES_PASSWORD != 0 {
            return true;
        }
    }
    let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, FALSE, pid);
    if process.is_null() {
        return true;
    }
    CloseHandle(process);
    false
}

#[cfg(windows)]
unsafe fn inject_replacement(backspaces: usize, left_arrows: usize) {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
        keybd_event, KEYEVENTF_KEYUP, VK_BACK, VK_CONTROL, VK_LEFT,
    };
    let tap = |vk: u16| {
        let key = vk as u8;
        keybd_event(key, 0, 0, 0);
        keybd_event(key, 0, KEYEVENTF_KEYUP, 0);
    };
    for _ in 0..backspaces {
        tap(VK_BACK);
    }
    let control = VK_CONTROL as u8;
    keybd_event(control, 0, 0, 0);
    tap(b'V' as u16);
    keybd_event(control, 0, KEYEVENTF_KEYUP, 0);
    for _ in 0..left_arrows {
        tap(VK_LEFT);
    }
}
