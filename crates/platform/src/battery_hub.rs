//! Battery Hub's device battery levels, over its local state pipe.
//!
//! Battery Hub serves `\\.\pipe\BatteryHub.State` (current user only): one JSON line in,
//! one JSON line out, always answered from its in-memory snapshot. When it is not running
//! the pipe cannot be opened. `refresh` wakes its poll threads before the reply.
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Threading::*;
use windows::Win32::System::IO::*;

const PIPE: &str = r"\\.\pipe\BatteryHub.State";
/// How long either direction may take before the answer is given up on.
const TIMEOUT_MS: u32 = 500;
const MAX_REPLY: usize = 1 << 20;

/// Battery Hub's snapshot as JSON, or `None` when it is not running or did not answer in time.
pub fn state(refresh: bool) -> Option<String> {
    let request: &[u8] = if refresh { b"{\"cmd\":\"state\",\"refresh\":true}\n" } else { b"{\"cmd\":\"state\"}\n" };
    unsafe {
        let h = CreateFileW(&HSTRING::from(PIPE), GENERIC_READ.0 | GENERIC_WRITE.0, FILE_SHARE_MODE(0), None, OPEN_EXISTING, FILE_FLAG_OVERLAPPED, None).ok()?;
        let out = exchange(h, request);
        let _ = CloseHandle(h);
        out
    }
}

unsafe fn exchange(h: HANDLE, request: &[u8]) -> Option<String> {
    unsafe {
        let event = CreateEventW(None, false, false, None).ok()?;
        let mut ov = OVERLAPPED { hEvent: event, ..Default::default() };
        let mut n = 0u32;
        if let Err(e) = WriteFile(h, Some(request), Some(&mut n), Some(&mut ov)) {
            if e.code() != ERROR_IO_PENDING.into() {
                let _ = CloseHandle(event);
                return None;
            }
            n = match wait(h, &ov, event) {
                Some(v) => v,
                None => {
                    let _ = CloseHandle(event);
                    return None;
                }
            };
        }
        if n as usize != request.len() {
            let _ = CloseHandle(event);
            return None;
        }
        let mut out = Vec::new();
        let mut buf = [0u8; 4096];
        loop {
            let mut ov = OVERLAPPED { hEvent: event, ..Default::default() };
            let mut n = 0u32;
            match ReadFile(h, Some(&mut buf), Some(&mut n), Some(&mut ov)) {
                Ok(()) => {}
                Err(e) if e.code() == ERROR_IO_PENDING.into() => {
                    n = match wait(h, &ov, event) {
                        Some(v) => v,
                        None => {
                            let _ = CloseHandle(event);
                            return None;
                        }
                    };
                }
                // The server closed its side after answering, or something broke.
                Err(_) => break,
            }
            if n == 0 {
                break;
            }
            out.extend_from_slice(&buf[..n as usize]);
            if out.contains(&b'\n') || out.len() > MAX_REPLY {
                break;
            }
        }
        let _ = CloseHandle(event);
        String::from_utf8(out).ok().map(|s| s.trim().to_string()).filter(|s| !s.is_empty())
    }
}

/// Waits for an overlapped operation. On a timeout the operation is cancelled and waited for,
/// so the stack buffers it used are no longer touched when this returns.
unsafe fn wait(h: HANDLE, ov: &OVERLAPPED, event: HANDLE) -> Option<u32> {
    unsafe {
        if WaitForSingleObject(event, TIMEOUT_MS) != WAIT_OBJECT_0 {
            let _ = CancelIoEx(h, Some(ov));
            let mut n = 0u32;
            let _ = GetOverlappedResult(h, ov, &mut n, true);
            return None;
        }
        let mut n = 0u32;
        GetOverlappedResult(h, ov, &mut n, false).ok()?;
        Some(n)
    }
}
