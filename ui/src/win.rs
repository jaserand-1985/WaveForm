//! The few Windows calls the app needs: text conversion, error text, ShellExecute, a Job Object
//! for the engine's process tree, the single-instance check, and the taskbar button's progress.

use std::ffi::c_void;
use std::mem::zeroed;
use std::os::windows::io::AsRawHandle;
use std::process::Child;
use std::ptr::{null, null_mut};
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE, HWND, LPARAM, WAIT_ABANDONED, WAIT_OBJECT_0};
use windows_sys::Win32::Media::Audio::{PlaySoundW, SND_ASYNC, SND_FILENAME, SND_NODEFAULT};
use windows_sys::Win32::System::Com::{CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx};
use windows_sys::Win32::System::Diagnostics::Debug::{FORMAT_MESSAGE_FROM_SYSTEM, FORMAT_MESSAGE_IGNORE_INSERTS, FormatMessageW};
use windows_sys::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE, JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectExtendedLimitInformation,
    SetInformationJobObject, TerminateJobObject,
};
use windows_sys::Win32::System::Threading::{
    CreateMutexW, OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW, WaitForSingleObject,
};
use windows_sys::Win32::UI::Shell::{SEE_MASK_FLAG_NO_UI, SEE_MASK_NOASYNC, SHELLEXECUTEINFOW, ShellExecuteExW};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    EnumWindows, GetWindowThreadProcessId, IsIconic, IsWindowVisible, MB_ICONWARNING, MB_OK, MB_SETFOREGROUND, MessageBoxW, SW_HIDE, SW_RESTORE, SW_SHOWNORMAL,
    SetForegroundWindow, ShowWindow,
};
use windows_sys::core::{BOOL, GUID, HRESULT};

use crate::{Error, Result};

pub fn last_error() -> u32 {
    unsafe { GetLastError() }
}

/// The system's text for a Win32 error code, e.g. "Access is denied."
pub fn error_message(code: u32) -> String {
    let mut buffer = [0u16; 512];
    let length = unsafe {
        FormatMessageW(FORMAT_MESSAGE_FROM_SYSTEM | FORMAT_MESSAGE_IGNORE_INSERTS, null(), code, 0, buffer.as_mut_ptr(), buffer.len() as u32, null())
    };
    let text = String::from_utf16_lossy(&buffer[..(length as usize).min(buffer.len())]);
    let text = text.trim_end();
    if text.is_empty() { format!("Windows error {code}") } else { text.to_string() }
}

/// NUL-terminated UTF-16 copy of `text`, for passing to W APIs.
pub fn to_wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain(Some(0)).collect()
}

/// Decodes up to the first NUL (or the whole slice when there is none).
pub fn from_wide_nul(text: &[u16]) -> String {
    let end = text.iter().position(|&unit| unit == 0).unwrap_or(text.len());
    String::from_utf16_lossy(&text[..end])
}

/// Opens a file, folder or program the way Explorer would.
pub fn shell_execute(file: &str, parameters: Option<&str>, verb: Option<&str>) -> Result<()> {
    let file = to_wide(file);
    let parameters = parameters.map(to_wide);
    let verb = verb.map(to_wide);
    let mut info: SHELLEXECUTEINFOW = unsafe { zeroed() };
    info.cbSize = size_of::<SHELLEXECUTEINFOW>() as u32;
    // NOASYNC: finish launching before returning, because the caller may exit right away.
    info.fMask = SEE_MASK_FLAG_NO_UI | SEE_MASK_NOASYNC;
    info.lpFile = file.as_ptr();
    info.lpParameters = parameters.as_ref().map_or(null(), |text| text.as_ptr());
    info.lpVerb = verb.as_ref().map_or(null(), |text| text.as_ptr());
    info.nShow = SW_SHOWNORMAL;
    if unsafe { ShellExecuteExW(&mut info) } != 0 { Ok(()) } else { Err(Error::msg(error_message(last_error()))) }
}

/// Opens a file or folder; errors are shown nowhere (the click simply does nothing).
pub fn open(path: &str) {
    let _ = shell_execute(path, None, None);
}

/// Opens Explorer with the file selected.
pub fn show_in_folder(path: &str) {
    let _ = shell_execute("explorer.exe", Some(&format!("/select,\"{path}\"")), None);
}

/// A Job Object that kills every process in it when it is closed or killed: the engine starts
/// ffmpeg as its own child, so ending the engine alone would leave the encoder running.
pub struct Job(HANDLE, std::sync::atomic::AtomicBool);

// A job handle may be used from any thread.
unsafe impl Send for Job {}
unsafe impl Sync for Job {}

impl Job {
    pub fn new() -> Option<Job> {
        let handle = unsafe { CreateJobObjectW(null(), null()) };
        if handle.is_null() {
            return None;
        }
        let job = Job(handle, std::sync::atomic::AtomicBool::new(false));
        let mut limits: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = unsafe { zeroed() };
        limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        let ok = unsafe {
            SetInformationJobObject(
                job.0,
                JobObjectExtendedLimitInformation,
                (&limits as *const JOBOBJECT_EXTENDED_LIMIT_INFORMATION).cast::<c_void>(),
                size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
            )
        };
        (ok != 0).then_some(job)
    }

    /// Puts a freshly started process in the job; the processes it starts later join it too.
    // Assigned right after the spawn, not from a suspended start: a render or a timing starts nothing before it has read
    // its whole request, which is sent after this.
    pub fn assign(&self, child: &Child) -> bool {
        unsafe { AssignProcessToJobObject(self.0, child.as_raw_handle() as HANDLE) != 0 }
    }

    /// Ends what is in the job, and anything put in it later (a Stop that comes before the process).
    pub fn kill(&self) {
        self.1.store(true, std::sync::atomic::Ordering::SeqCst);
        unsafe { TerminateJobObject(self.0, 1) };
    }

    pub fn killed(&self) -> bool {
        self.1.load(std::sync::atomic::Ordering::SeqCst)
    }
}

impl Drop for Job {
    fn drop(&mut self) {
        unsafe { CloseHandle(self.0) };
    }
}

/// The visible top-level window of another running copy of this exe (by its file name), if any. Not by
/// title: an Explorer window on Videos\WaveForm has the same one, and a render puts its progress in it.
fn other_window() -> HWND {
    struct Search {
        exe: String,
        own: u32,
        found: HWND,
    }
    unsafe extern "system" fn visit(window: HWND, data: LPARAM) -> BOOL {
        let search = unsafe { &mut *(data as *mut Search) };
        let mut pid = 0u32;
        unsafe { GetWindowThreadProcessId(window, &mut pid) };
        if pid == search.own || unsafe { IsWindowVisible(window) } == 0 {
            return 1;
        }
        let process = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
        if process.is_null() {
            return 1;
        }
        let mut buffer = [0u16; 1024];
        let mut length = buffer.len() as u32;
        let ok = unsafe { QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, buffer.as_mut_ptr(), &mut length) };
        unsafe { CloseHandle(process) };
        let path = String::from_utf16_lossy(&buffer[..length as usize]);
        if ok != 0 && path.rsplit('\\').next().is_some_and(|name| name.eq_ignore_ascii_case(&search.exe)) {
            search.found = window;
            return 0;
        }
        1
    }
    let exe = std::env::current_exe().ok().and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned())).unwrap_or_default();
    let mut search = Search { exe, own: std::process::id(), found: std::ptr::null_mut() };
    unsafe { EnumWindows(Some(visit), &mut search as *mut Search as LPARAM) };
    search.found
}

/// True when this is the only running WaveForm. A second start brings the first window forward and returns false.
/// The mutex is owned for the life of the process: a copy started while this one closes (its window already hidden,
/// saving) finds no window, waits for it to end, then runs, instead of quitting with nothing left running.
pub fn single_instance() -> bool {
    let name = to_wide("Local\\WaveForm.SingleInstance");
    let handle = unsafe { CreateMutexW(null(), 1, name.as_ptr()) };
    if handle.is_null() || last_error() != ERROR_ALREADY_EXISTS {
        return true; // created, and owned
    }
    for _ in 0..30 {
        let window = other_window();
        if !window.is_null() {
            unsafe {
                if IsIconic(window) != 0 {
                    ShowWindow(window, SW_RESTORE);
                }
                SetForegroundWindow(window);
            }
            return false;
        }
        // No window yet (still starting) or any more (closing): wait a little for it to end.
        match unsafe { WaitForSingleObject(handle, 500) } {
            WAIT_OBJECT_0 | WAIT_ABANDONED => return true,
            _ => {}
        }
    }
    false
}

/// Hides this process's windows at once (closing: what remains is saving and stopping, out of sight).
pub fn hide_own_windows() {
    unsafe extern "system" fn visit(window: HWND, own: LPARAM) -> BOOL {
        let mut pid = 0u32;
        unsafe { GetWindowThreadProcessId(window, &mut pid) };
        if pid as LPARAM == own && unsafe { IsWindowVisible(window) } != 0 {
            unsafe { ShowWindow(window, SW_HIDE) };
        }
        1
    }
    unsafe { EnumWindows(Some(visit), std::process::id() as LPARAM) };
}

/// A plain Windows message box (the app has no console: this is how a failure at start is said).
pub fn message_box(title: &str, text: &str) {
    let (title, text) = (to_wide(title), to_wide(text));
    unsafe { MessageBoxW(std::ptr::null_mut(), text.as_ptr(), title.as_ptr(), MB_OK | MB_ICONWARNING | MB_SETFOREGROUND) };
}

/// Plays a WAV file without waiting; a new sound stops the last one.
pub fn play_wav(path: &std::path::Path) {
    let wide = to_wide(&path.to_string_lossy());
    unsafe { PlaySoundW(wide.as_ptr(), std::ptr::null_mut(), SND_FILENAME | SND_ASYNC | SND_NODEFAULT) };
}

pub fn stop_sound() {
    unsafe { PlaySoundW(null(), std::ptr::null_mut(), 0) };
}

/// What the taskbar button's progress bar shows.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Progress {
    /// No bar.
    None,
    /// Green, this many thousandths full.
    Normal(u64),
    /// Red and full: the render ended with an error or a song that failed.
    Error,
}

const CLSID_TASKBAR_LIST: GUID = GUID::from_u128(0x56fdf344_fd6d_11d0_958a_006097c9a090);
const IID_ITASKBAR_LIST3: GUID = GUID::from_u128(0xea1afb91_9e28_4b86_90e9_9e9f8a5eefaf);
const TBPF_NOPROGRESS: i32 = 0;
const TBPF_NORMAL: i32 = 2;
const TBPF_ERROR: i32 = 4;

/// ITaskbarList3's methods as far as SetProgressState, in their order (IUnknown, ITaskbarList, ITaskbarList2, then 3).
#[repr(C)]
struct TaskbarListVtbl {
    _query_interface: usize,
    _add_ref: usize,
    release: unsafe extern "system" fn(*mut c_void) -> u32,
    hr_init: unsafe extern "system" fn(*mut c_void) -> HRESULT,
    _add_tab_to_mark_fullscreen: [usize; 5], // AddTab, DeleteTab, ActivateTab, SetActiveAlt, MarkFullscreenWindow
    set_progress_value: unsafe extern "system" fn(*mut c_void, HWND, u64, u64) -> HRESULT,
    set_progress_state: unsafe extern "system" fn(*mut c_void, HWND, i32) -> HRESULT,
}

/// The taskbar button's progress bar (ITaskbarList3), on the window's own thread. While a render runs it fills with
/// the batch; it goes red when a render ended badly, until the window is looked at.
pub struct Taskbar {
    list: *mut *const TaskbarListVtbl,
    shown: Option<(Progress, Instant)>,
}

impl Taskbar {
    /// None when Windows has no taskbar list to give (a server core, a shell replaced).
    pub fn new() -> Option<Taskbar> {
        unsafe {
            CoInitializeEx(null(), COINIT_APARTMENTTHREADED as u32); // already done for the window (OLE): S_FALSE, fine
            let mut p: *mut c_void = null_mut();
            if CoCreateInstance(&CLSID_TASKBAR_LIST, null_mut(), CLSCTX_INPROC_SERVER, &IID_ITASKBAR_LIST3, &mut p) < 0 || p.is_null() {
                return None;
            }
            let list = p as *mut *const TaskbarListVtbl;
            if ((**list).hr_init)(p) < 0 {
                ((**list).release)(p);
                return None;
            }
            Some(Taskbar { list, shown: None })
        }
    }

    /// Shows `progress` on the button of `window`. A bar is sent again every two seconds: the button may not have been
    /// made yet when it was first sent, or Explorer was restarted.
    pub fn show(&mut self, window: HWND, progress: Progress) {
        let again = progress != Progress::None && self.shown.is_some_and(|(_, at)| at.elapsed() > Duration::from_secs(2));
        if self.shown.is_some_and(|(p, _)| p == progress) && !again {
            return;
        }
        unsafe {
            let (v, p) = (&**self.list, self.list as *mut c_void);
            match progress {
                Progress::None => {
                    (v.set_progress_state)(p, window, TBPF_NOPROGRESS);
                }
                Progress::Normal(k) => {
                    (v.set_progress_state)(p, window, TBPF_NORMAL);
                    (v.set_progress_value)(p, window, k.min(1000), 1000);
                }
                Progress::Error => {
                    (v.set_progress_state)(p, window, TBPF_ERROR);
                    (v.set_progress_value)(p, window, 1000, 1000);
                }
            }
        }
        self.shown = Some((progress, Instant::now()));
    }
}

impl Drop for Taskbar {
    fn drop(&mut self) {
        unsafe { ((**self.list).release)(self.list as *mut c_void) };
    }
}
