//! Downloads through WinHTTP: the system's own TLS, certificates and proxy settings (as the app's updater does it).

use std::ffi::c_void;
use std::io;
use std::ptr::{null, null_mut};

use windows_sys::Win32::Networking::WinHttp::{
    URL_COMPONENTS, WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, WINHTTP_FLAG_SECURE, WINHTTP_INTERNET_SCHEME_HTTPS, WINHTTP_QUERY_FLAG_NUMBER,
    WINHTTP_QUERY_STATUS_CODE, WinHttpCloseHandle, WinHttpConnect, WinHttpCrackUrl, WinHttpOpen, WinHttpOpenRequest, WinHttpQueryHeaders, WinHttpReadData,
    WinHttpReceiveResponse, WinHttpSendRequest, WinHttpSetTimeouts,
};

struct Handle(*mut c_void);

impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: `opened` let only a live handle in; it is closed once.
        unsafe { WinHttpCloseHandle(self.0) };
    }
}

fn opened(handle: *mut c_void) -> Result<Handle, String> {
    if handle.is_null() { Err(failure()) } else { Ok(Handle(handle)) }
}

fn failure() -> String {
    let error = io::Error::last_os_error();
    // WinHTTP's own codes have no text in Windows' message table.
    match error.raw_os_error() {
        Some(12002) => "the connection timed out".into(),
        Some(12007) => "the server was not found: is this PC online?".into(),
        Some(12029) => "the server could not be reached".into(),
        Some(12030 | 12152) => "the connection was interrupted".into(),
        Some(12175) => "a secure connection to the server could not be made".into(),
        Some(code @ 12000..=12999) => format!("network error {code}"),
        _ => error.to_string(),
    }
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

/// Gets `url`, following redirects (never from https to http), and passes what comes to `take`, piece by piece.
pub fn get(url: &str, take: &mut dyn FnMut(&[u8]) -> Result<(), String>) -> Result<(), String> {
    let address = wide(url);
    // SAFETY: null-terminated strings, and buffers of the sizes given; every handle is closed after its last use.
    unsafe {
        let mut parts = URL_COMPONENTS { dwStructSize: size_of::<URL_COMPONENTS>() as u32, ..std::mem::zeroed() };
        // Lengths without buffers ask for places in the address itself.
        (parts.dwHostNameLength, parts.dwUrlPathLength) = (u32::MAX, u32::MAX);
        if WinHttpCrackUrl(address.as_ptr(), 0, 0, &mut parts) == 0 {
            return Err(failure());
        }
        let host: Vec<u16> = std::slice::from_raw_parts(parts.lpszHostName, parts.dwHostNameLength as usize).iter().copied().chain([0]).collect();
        let secure = if parts.nScheme == WINHTTP_INTERNET_SCHEME_HTTPS { WINHTTP_FLAG_SECURE } else { 0 };
        let session = opened(WinHttpOpen(wide("WaveForm").as_ptr(), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, null(), null(), 0))?;
        WinHttpSetTimeouts(session.0, 60_000, 60_000, 60_000, 60_000);
        let connection = opened(WinHttpConnect(session.0, host.as_ptr(), parts.nPort, 0))?;
        let request = opened(WinHttpOpenRequest(connection.0, wide("GET").as_ptr(), parts.lpszUrlPath, null(), null(), null(), secure))?;
        if WinHttpSendRequest(request.0, null(), 0, null(), 0, 0, 0) == 0 || WinHttpReceiveResponse(request.0, null_mut()) == 0 {
            return Err(failure());
        }
        let (mut status, mut size) = (0u32, size_of::<u32>() as u32);
        let query = WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER;
        if WinHttpQueryHeaders(request.0, query, null(), (&raw mut status).cast(), &mut size, null_mut()) == 0 {
            return Err(failure());
        }
        if status != 200 {
            return Err(format!("the server answered with error {status}"));
        }
        let mut buffer = vec![0u8; 1 << 18];
        loop {
            let mut read = 0;
            if WinHttpReadData(request.0, buffer.as_mut_ptr().cast(), buffer.len() as u32, &mut read) == 0 {
                return Err(failure());
            }
            if read == 0 {
                return Ok(());
            }
            take(&buffer[..read as usize])?;
        }
    }
}
