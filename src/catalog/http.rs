//! WinHTTP 同步 GET 客户端：仅负责传输，不携带业务语义。

use crate::error::{AppError, Result};
use crate::ports::ImageFetcher;
use std::ffi::c_void;
use windows::core::PCWSTR;
use windows::Win32::Networking::WinHttp::*;

/// 同步 WinHTTP 客户端。
pub struct HttpClient {
    user_agent: String,
    client_timeout_ms: u32,
    request_timeout_ms: u32,
}

impl HttpClient {
    pub fn new(
        user_agent: impl Into<String>,
        client_timeout_secs: u64,
        request_timeout_secs: u64,
    ) -> Self {
        Self {
            user_agent: user_agent.into(),
            client_timeout_ms: (client_timeout_secs * 1000) as u32,
            request_timeout_ms: (request_timeout_secs * 1000) as u32,
        }
    }

    pub fn get_bytes(&self, url: &str) -> Result<Vec<u8>> {
        self.get_bytes_with_timeout(url, self.request_timeout_ms)
    }

    fn get_bytes_with_timeout(&self, url: &str, timeout_ms: u32) -> Result<Vec<u8>> {
        let effective_timeout = self.client_timeout_ms.max(timeout_ms);
        let parsed = ParsedUrl::parse(url)?;
        let user_agent = to_wide(&self.user_agent);
        let host = to_wide(&parsed.host);
        let path = to_wide(&parsed.path);

        unsafe {
            let session = HttpHandle::new(WinHttpOpen(
                PCWSTR(user_agent.as_ptr()),
                WINHTTP_ACCESS_TYPE_DEFAULT_PROXY,
                PCWSTR::null(),
                PCWSTR::null(),
                0,
            ))?;
            set_timeouts(&session, effective_timeout)?;

            let connect = HttpHandle::new(WinHttpConnect(
                session.raw(),
                PCWSTR(host.as_ptr()),
                parsed.port,
                0,
            ))?;

            let flags = if parsed.secure {
                WINHTTP_FLAG_SECURE
            } else {
                WINHTTP_OPEN_REQUEST_FLAGS(0)
            };

            let request = HttpHandle::new(WinHttpOpenRequest(
                connect.raw(),
                windows::core::w!("GET"),
                PCWSTR(path.as_ptr()),
                PCWSTR::null(),
                PCWSTR::null(),
                std::ptr::null(),
                flags,
            ))?;

            WinHttpSendRequest(request.raw(), None, None, 0, 0, 0)?;
            WinHttpReceiveResponse(request.raw(), std::ptr::null_mut())?;

            let status = query_status_code(&request)?;
            if !(200..300).contains(&status) {
                return Err(AppError::msg(format!("HTTP {status} for {url}")));
            }

            read_response_body(&request)
        }
    }
}

impl ImageFetcher for HttpClient {
    fn get_bytes(&self, url: &str) -> Result<Vec<u8>> {
        HttpClient::get_bytes(self, url)
    }
}

struct HttpHandle(*mut c_void);

impl HttpHandle {
    fn new(ptr: *mut c_void) -> Result<Self> {
        if ptr.is_null() {
            Err(AppError::msg("WinHTTP handle is null"))
        } else {
            Ok(Self(ptr))
        }
    }

    fn raw(&self) -> *mut c_void {
        self.0
    }
}

impl Drop for HttpHandle {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                let _ = WinHttpCloseHandle(self.0);
            }
        }
    }
}

fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

struct ParsedUrl {
    host: String,
    port: u16,
    path: String,
    secure: bool,
}

impl ParsedUrl {
    fn parse(url: &str) -> Result<Self> {
        let url = url.trim();
        let (rest, secure) = if let Some(r) = url.strip_prefix("https://") {
            (r, true)
        } else if let Some(r) = url.strip_prefix("http://") {
            (r, false)
        } else {
            return Err(AppError::msg(format!("unsupported URL scheme: {url}")));
        };

        let (host_port, path) = match rest.find('/') {
            Some(i) => (&rest[..i], rest[i..].to_string()),
            None => (rest, "/".to_string()),
        };

        let (host, port) = match host_port.rsplit_once(':') {
            Some((h, p)) if !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()) => (
                h.to_string(),
                p.parse().unwrap_or(if secure { 443 } else { 80 }),
            ),
            _ => (host_port.to_string(), if secure { 443 } else { 80 }),
        };

        Ok(Self {
            host,
            port,
            path,
            secure,
        })
    }
}

fn set_timeouts(handle: &HttpHandle, timeout_ms: u32) -> Result<()> {
    for option in [
        WINHTTP_OPTION_CONNECT_TIMEOUT,
        WINHTTP_OPTION_SEND_TIMEOUT,
        WINHTTP_OPTION_RECEIVE_TIMEOUT,
        WINHTTP_OPTION_RESOLVE_TIMEOUT,
    ] {
        let bytes = timeout_ms.to_le_bytes();
        unsafe {
            WinHttpSetOption(Some(handle.raw()), option, Some(&bytes))?;
        }
    }
    Ok(())
}

fn query_status_code(request: &HttpHandle) -> Result<u32> {
    let mut status = 0u32;
    let mut size = std::mem::size_of::<u32>() as u32;
    unsafe {
        WinHttpQueryHeaders(
            request.raw(),
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            PCWSTR::null(),
            Some(&mut status as *mut _ as *mut c_void),
            &mut size,
            std::ptr::null_mut(),
        )?;
    }
    Ok(status)
}

fn read_response_body(request: &HttpHandle) -> Result<Vec<u8>> {
    let mut body = Vec::new();
    loop {
        let mut available = 0u32;
        unsafe {
            WinHttpQueryDataAvailable(request.raw(), &mut available)?;
        }
        if available == 0 {
            break;
        }

        let mut chunk = vec![0u8; available as usize];
        let mut read = 0u32;
        unsafe {
            WinHttpReadData(
                request.raw(),
                chunk.as_mut_ptr() as *mut c_void,
                available,
                &mut read,
            )?;
        }
        chunk.truncate(read as usize);
        body.extend_from_slice(&chunk);
    }
    Ok(body)
}
