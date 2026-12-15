use std::ffi::CStr;
use std::os::raw::{c_char, c_int};

extern "C" {
    fn onekit_run_key_tap(callback: unsafe extern "C" fn(*const c_char, u16, u64, i32));
    fn onekit_replace_typed(backs: c_int, lefts: c_int);
    fn onekit_accessibility(prompt: c_int) -> c_int;
    fn onekit_screen_granted() -> c_int;
    fn onekit_screen_request();
    fn onekit_open_privacy(anchor: *const c_char);
    fn onekit_secure_input() -> c_int;
    fn onekit_frontmost_is_onekit() -> c_int;
    fn onekit_frontmost_pid() -> c_int;
    fn onekit_paste_into_pid(pid: c_int) -> c_int;
    fn onekit_pasteboard(
        types_out: *mut u8,
        types_cap: usize,
        source_out: *mut u8,
        source_cap: usize,
        change: *mut u64,
    ) -> c_int;
    fn onekit_ocr_languages(out: *mut u8, out_cap: usize, err: *mut u8, err_cap: usize) -> c_int;
    fn onekit_ocr_png(
        bytes: *const u8,
        len: usize,
        language: *const c_char,
        out: *mut u8,
        out_cap: usize,
        err: *mut u8,
        err_cap: usize,
    ) -> c_int;
}

fn lossy(bytes: &[u8]) -> String {
    let end = bytes
        .iter()
        .position(|byte| *byte == 0)
        .unwrap_or(bytes.len());
    String::from_utf8_lossy(&bytes[..end]).trim().to_string()
}

pub fn run_key_tap() {
    unsafe { onekit_run_key_tap(on_key) }
}

unsafe extern "C" fn on_key(text: *const c_char, keycode: u16, flags: u64, pid: i32) {
    let text = if text.is_null() {
        ""
    } else {
        CStr::from_ptr(text).to_str().unwrap_or("")
    };
    crate::expander::on_mac_key(text, keycode, flags, pid);
}

pub fn replace_typed(backs: usize, lefts: usize) {
    unsafe { onekit_replace_typed(backs as c_int, lefts as c_int) }
}

pub fn accessibility(prompt: bool) -> bool {
    unsafe { onekit_accessibility(if prompt { 1 } else { 0 }) == 1 }
}

pub fn screen_granted() -> bool {
    unsafe { onekit_screen_granted() == 1 }
}

pub fn request_screen() {
    unsafe { onekit_screen_request() }
}

pub fn open_privacy(anchor: &str) {
    let mut bytes = anchor.as_bytes().to_vec();
    bytes.push(0);
    unsafe { onekit_open_privacy(bytes.as_ptr() as *const c_char) }
}

pub fn secure_input() -> bool {
    unsafe { onekit_secure_input() == 1 }
}

pub fn frontmost_is_onekit() -> bool {
    unsafe { onekit_frontmost_is_onekit() == 1 }
}

pub fn frontmost_pid() -> i32 {
    unsafe { onekit_frontmost_pid() }
}

pub fn paste_into_pid(pid: i32) -> bool {
    unsafe { onekit_paste_into_pid(pid) == 1 }
}

pub fn pasteboard() -> (Vec<String>, Option<String>, u64) {
    let mut types = vec![0u8; 16 * 1024];
    let mut source = vec![0u8; 512];
    let mut change = 0u64;
    let status = unsafe {
        onekit_pasteboard(
            types.as_mut_ptr(),
            types.len(),
            source.as_mut_ptr(),
            source.len(),
            &mut change,
        )
    };
    if status != 0 {
        return (Vec::new(), None, change);
    }
    let formats = lossy(&types)
        .split('\n')
        .filter(|line| !line.is_empty())
        .map(|line| line.to_string())
        .collect();
    let source = lossy(&source);
    let owner = if source.is_empty() {
        None
    } else {
        Some(source)
    };
    (formats, owner, change)
}

pub fn ocr_languages() -> Result<Vec<(String, String)>, String> {
    let mut out = vec![0u8; 32 * 1024];
    let mut err = vec![0u8; 1024];
    let status =
        unsafe { onekit_ocr_languages(out.as_mut_ptr(), out.len(), err.as_mut_ptr(), err.len()) };
    if status != 0 {
        let message = lossy(&err);
        return Err(if message.is_empty() {
            "Apple Vision could not list recognition languages.".into()
        } else {
            message
        });
    }
    let mut languages = Vec::new();
    for line in lossy(&out).lines() {
        let (tag, name) = line.split_once('\t').unwrap_or((line, line));
        if !tag.is_empty() {
            languages.push((tag.to_string(), name.to_string()));
        }
    }
    Ok(languages)
}

pub fn ocr_png(bytes: &[u8], language: &str) -> Result<String, String> {
    let mut language = language.as_bytes().to_vec();
    language.push(0);
    let mut out = vec![0u8; 512 * 1024];
    let mut err = vec![0u8; 1024];
    let status = unsafe {
        onekit_ocr_png(
            bytes.as_ptr(),
            bytes.len(),
            language.as_ptr() as *const c_char,
            out.as_mut_ptr(),
            out.len(),
            err.as_mut_ptr(),
            err.len(),
        )
    };
    if status != 0 {
        let message = lossy(&err);
        return Err(if message.is_empty() {
            "Apple Vision could not read that image.".into()
        } else {
            message
        });
    }
    Ok(lossy(&out))
}

pub fn ensure_screen_recording() -> Result<(), String> {
    use std::sync::atomic::{AtomicBool, Ordering};
    if screen_granted() {
        return Ok(());
    }
    static ASKED: AtomicBool = AtomicBool::new(false);
    if !ASKED.swap(true, Ordering::SeqCst) {
        request_screen();
        open_privacy("Privacy_ScreenCapture");
    }
    if screen_granted() {
        return Ok(());
    }
    Err(
        "OneKit needs Screen Recording to capture the screen or read text from it. Turn on OneKit in System Settings, Privacy & Security, Screen Recording, then try the shortcut again."
            .into(),
    )
}
