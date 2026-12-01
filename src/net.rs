//! Minimal HTTPS POST through WinHTTP, which ships with Windows, so no TLS library is bundled.

use std::ffi::c_void;
use std::ptr;

use windows::core::{w, HSTRING, PCWSTR};
use windows::Win32::Networking::WinHttp::{
    WinHttpCloseHandle, WinHttpConnect, WinHttpOpen, WinHttpOpenRequest, WinHttpQueryDataAvailable,
    WinHttpQueryHeaders, WinHttpReadData, WinHttpReceiveResponse, WinHttpSendRequest,
    WinHttpSetTimeouts, INTERNET_DEFAULT_HTTPS_PORT, WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
    WINHTTP_FLAG_SECURE, WINHTTP_QUERY_FLAG_NUMBER, WINHTTP_QUERY_STATUS_CODE,
};

use crate::error::AppError;
use crate::i18n;

/// Browsers' user agent; both services reject unusual clients more often.
const USER_AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 \
                          (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";
/// Responses larger than this are cut off; neither service sends anything close.
const MAX_RESPONSE: usize = 16 * 1024 * 1024;
const TIMEOUT_MS: i32 = 60_000;

pub struct Response {
    pub status: u32,
    pub body: Vec<u8>,
}

/// Closes a WinHTTP handle when dropped.
struct Handle(*mut c_void);

impl Handle {
    fn new(raw: *mut c_void, what: &str) -> Result<Self, AppError> {
        if raw.is_null() {
            Err(network_error(what, windows::core::Error::from_win32()))
        } else {
            Ok(Self(raw))
        }
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: the handle came from WinHTTP and is closed exactly once.
        let _ = unsafe { WinHttpCloseHandle(self.0) };
    }
}

fn network_error(what: &str, err: impl std::fmt::Display) -> AppError {
    AppError::Network(format!("{what}: {err}"))
}

/// Sends `body` to `https://{host}{path}`. `headers` are `Name: value` lines separated by `\r\n`.
pub fn post(host: &str, path: &str, headers: &str, body: &[u8]) -> Result<Response, AppError> {
    let length = u32::try_from(body.len()).map_err(|_| {
        network_error(
            i18n::pick("istek", "request"),
            i18n::pick("çok büyük", "too large"),
        )
    })?;
    let agent = HSTRING::from(USER_AGENT);
    let host = HSTRING::from(host);
    let path = HSTRING::from(path);
    let headers: Vec<u16> = headers.encode_utf16().collect();

    // SAFETY: all strings are null-terminated HSTRINGs that outlive the calls; null proxy
    // arguments are allowed with automatic proxy detection.
    let session = Handle::new(
        unsafe {
            WinHttpOpen(
                &agent,
                WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
                PCWSTR::null(),
                PCWSTR::null(),
                0,
            )
        },
        i18n::pick("bağlantı açılamadı", "could not open a session"),
    )?;
    // SAFETY: `session` is a valid WinHTTP session handle.
    unsafe { WinHttpSetTimeouts(session.0, TIMEOUT_MS, TIMEOUT_MS, TIMEOUT_MS, TIMEOUT_MS) }
        .map_err(|err| {
            network_error(
                i18n::pick("zaman aşımı ayarlanamadı", "could not set timeouts"),
                err,
            )
        })?;
    // SAFETY: `session` is valid and `host` is a null-terminated string.
    let connection = Handle::new(
        unsafe { WinHttpConnect(session.0, &host, INTERNET_DEFAULT_HTTPS_PORT, 0) },
        i18n::pick("sunucuya bağlanılamadı", "could not connect to the server"),
    )?;
    // SAFETY: `connection` is valid; a null accept-types pointer means "any".
    let request = Handle::new(
        unsafe {
            WinHttpOpenRequest(
                connection.0,
                w!("POST"),
                &path,
                PCWSTR::null(),
                PCWSTR::null(),
                ptr::null(),
                WINHTTP_FLAG_SECURE,
            )
        },
        i18n::pick("istek oluşturulamadı", "could not create the request"),
    )?;
    let extra = (!headers.is_empty()).then_some(headers.as_slice());
    // SAFETY: `body` stays alive and unchanged until the call returns, and its length is passed.
    unsafe {
        WinHttpSendRequest(
            request.0,
            extra,
            Some(body.as_ptr().cast()),
            length,
            length,
            0,
        )
    }
    .map_err(|err| {
        network_error(
            i18n::pick("istek gönderilemedi", "could not send the request"),
            err,
        )
    })?;
    // SAFETY: `request` is valid and the reserved argument must be null.
    unsafe { WinHttpReceiveResponse(request.0, ptr::null_mut()) }
        .map_err(|err| network_error(i18n::pick("yanıt alınamadı", "no response"), err))?;

    let mut status = 0_u32;
    let mut size = std::mem::size_of::<u32>() as u32;
    // SAFETY: the buffer is a live u32 and `size` holds its length in bytes.
    unsafe {
        WinHttpQueryHeaders(
            request.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            PCWSTR::null(),
            Some(ptr::from_mut(&mut status).cast()),
            &mut size,
            ptr::null_mut(),
        )
    }
    .map_err(|err| {
        network_error(
            i18n::pick("yanıt okunamadı", "could not read the response"),
            err,
        )
    })?;

    let mut body = Vec::new();
    loop {
        let mut available = 0_u32;
        // SAFETY: `available` is a live u32 that receives the count.
        unsafe { WinHttpQueryDataAvailable(request.0, &mut available) }.map_err(|err| {
            network_error(
                i18n::pick("yanıt okunamadı", "could not read the response"),
                err,
            )
        })?;
        if available == 0 || body.len() >= MAX_RESPONSE {
            break;
        }
        let start = body.len();
        body.resize(start + available as usize, 0);
        let mut read = 0_u32;
        // SAFETY: the destination has exactly `available` writable bytes after `start`.
        unsafe {
            WinHttpReadData(
                request.0,
                body[start..].as_mut_ptr().cast(),
                available,
                &mut read,
            )
        }
        .map_err(|err| {
            network_error(
                i18n::pick("yanıt okunamadı", "could not read the response"),
                err,
            )
        })?;
        body.truncate(start + read as usize);
        if read == 0 {
            break;
        }
    }
    Ok(Response { status, body })
}
