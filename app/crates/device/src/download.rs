//! Baixa a 5.02 do servidor da própria Akko, pela API HTTP do Windows.

use std::{ffi::c_void, ptr::null};

const HOST: &str = "api2.rongyuan.tech";
const PORT: u16 = 3816;
const PATH: &str = "/download/fw_upgrade_file/2782_v502";
/// O arquivo tem 55 KB.
const LIMIT: usize = 1 << 20;
const TIMEOUT_MS: i32 = 10_000;

const AUTOMATIC_PROXY: u32 = 4;
const SECURE: u32 = 0x0080_0000;
const STATUS_AS_NUMBER: u32 = 19 | 0x2000_0000;

type Handle = *mut c_void;

#[link(name = "winhttp")]
extern "system" {
    fn WinHttpOpen(agent: *const u16, access: u32, proxy: *const u16, bypass: *const u16, flags: u32) -> Handle;
    fn WinHttpSetTimeouts(session: Handle, resolve: i32, connect: i32, send: i32, receive: i32) -> i32;
    fn WinHttpConnect(session: Handle, host: *const u16, port: u16, reserved: u32) -> Handle;
    fn WinHttpOpenRequest(
        connection: Handle,
        verb: *const u16,
        path: *const u16,
        version: *const u16,
        referrer: *const u16,
        accept: *const *const u16,
        flags: u32,
    ) -> Handle;
    fn WinHttpSendRequest(
        request: Handle,
        headers: *const u16,
        headers_len: u32,
        body: *const c_void,
        body_len: u32,
        total: u32,
        context: usize,
    ) -> i32;
    fn WinHttpReceiveResponse(request: Handle, reserved: *mut c_void) -> i32;
    fn WinHttpQueryHeaders(
        request: Handle,
        what: u32,
        name: *const u16,
        buffer: *mut c_void,
        len: *mut u32,
        index: *mut u32,
    ) -> i32;
    fn WinHttpReadData(request: Handle, buffer: *mut c_void, len: u32, read: *mut u32) -> i32;
    fn WinHttpCloseHandle(handle: Handle) -> i32;
}

struct Owned(Handle);

impl Owned {
    fn new(handle: Handle) -> Option<Self> {
        (!handle.is_null()).then_some(Owned(handle))
    }
}

impl Drop for Owned {
    fn drop(&mut self) {
        // SAFETY: `Owned` só guarda identificadores válidos, e cada um uma vez.
        unsafe { WinHttpCloseHandle(self.0) };
    }
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

/// O arquivo como o servidor manda, compactado. `None` sem internet ou se o
/// servidor recusar. Quem recebe confere o conteúdo.
pub fn official() -> Option<Vec<u8>> {
    let (agent, host, verb, path) = (wide("TEC"), wide(HOST), wide("GET"), wide(PATH));
    // SAFETY: os textos terminam em zero e vivem até o fim da função, e os três
    // identificadores são fechados na ordem inversa, pelo `Drop`.
    unsafe {
        let session = Owned::new(WinHttpOpen(agent.as_ptr(), AUTOMATIC_PROXY, null(), null(), 0))?;
        WinHttpSetTimeouts(session.0, TIMEOUT_MS, TIMEOUT_MS, TIMEOUT_MS, TIMEOUT_MS);
        let connection = Owned::new(WinHttpConnect(session.0, host.as_ptr(), PORT, 0))?;
        let request =
            Owned::new(WinHttpOpenRequest(connection.0, verb.as_ptr(), path.as_ptr(), null(), null(), null(), SECURE))?;
        if WinHttpSendRequest(request.0, null(), 0, null(), 0, 0, 0) == 0
            || WinHttpReceiveResponse(request.0, std::ptr::null_mut()) == 0
        {
            return None;
        }
        let (mut status, mut len) = (0u32, 4u32);
        let index = std::ptr::null_mut();
        let known =
            WinHttpQueryHeaders(request.0, STATUS_AS_NUMBER, null(), (&raw mut status).cast(), &raw mut len, index);
        if known == 0 || status != 200 {
            return None;
        }
        let mut file = Vec::new();
        let mut chunk = [0u8; 8192];
        loop {
            let mut read = 0;
            if WinHttpReadData(request.0, chunk.as_mut_ptr().cast(), chunk.len() as u32, &raw mut read) == 0 {
                return None;
            }
            if read == 0 {
                return Some(file);
            }
            file.extend_from_slice(&chunk[..read as usize]);
            if file.len() > LIMIT {
                return None;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore = "usa a internet"]
    fn servidor_ainda_tem_a_oficial() {
        let file = super::official().expect("sem internet, ou o servidor mudou");
        assert!(crate::update::Image::official(&file).is_some());
    }
}
