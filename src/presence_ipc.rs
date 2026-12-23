//! The documented Discord desktop IPC protocol. A worker owns the connection, not the UI.
use serde_json::{Value, json};
use std::io::{self, ErrorKind, Read, Write};
use std::time::{Duration, Instant};

const MAX: usize = 64 * 1024;
const WAIT: Duration = Duration::from_secs(2);
fn bad(msg: &'static str) -> io::Error {
    io::Error::new(ErrorKind::InvalidData, msg)
}
#[cfg(windows)]
type Wire = std::fs::File;
#[cfg(unix)]
type Wire = std::os::unix::net::UnixStream;
#[cfg(windows)]
fn open() -> io::Result<Wire> {
    for n in 0..10 {
        if let Ok(s) = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open(format!(r"\\.\pipe\discord-ipc-{n}"))
        {
            return Ok(s);
        }
    }
    Err(io::Error::new(
        ErrorKind::NotFound,
        "Discord desktop is not running",
    ))
}
#[cfg(unix)]
fn open() -> io::Result<Wire> {
    let roots = ["XDG_RUNTIME_DIR", "TMPDIR", "TMP", "TEMP"]
        .iter()
        .filter_map(std::env::var_os)
        .map(std::path::PathBuf::from)
        .chain(std::iter::once(std::path::PathBuf::from("/tmp")));
    for root in roots {
        if !root.is_absolute() {
            continue;
        }
        for sub in ["", "app/com.discordapp.Discord", "snap.discord"] {
            for n in 0..10 {
                if let Ok(s) = Wire::connect(root.join(sub).join(format!("discord-ipc-{n}"))) {
                    s.set_nonblocking(true)?;
                    return Ok(s);
                }
            }
        }
    }
    Err(io::Error::new(
        ErrorKind::NotFound,
        "Discord desktop is not running",
    ))
}
#[cfg(windows)]
fn read_available(s: &mut Wire, b: &mut [u8]) -> io::Result<usize> {
    use std::ffi::c_void;
    use std::os::windows::io::AsRawHandle;
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn PeekNamedPipe(
            h: *mut c_void,
            buf: *mut c_void,
            cap: u32,
            read: *mut u32,
            available: *mut u32,
            left: *mut u32,
        ) -> i32;
    }
    let mut available = 0;
    // s owns a live pipe; PeekNamedPipe writes only to the local u32 until it returns.
    let ok = unsafe {
        PeekNamedPipe(
            s.as_raw_handle(),
            std::ptr::null_mut(),
            0,
            std::ptr::null_mut(),
            &mut available,
            std::ptr::null_mut(),
        )
    };
    if ok == 0 {
        return Err(io::Error::last_os_error());
    }
    if available == 0 {
        return Err(ErrorKind::WouldBlock.into());
    }
    let n = (available as usize).min(b.len());
    s.read(&mut b[..n])
}
#[cfg(unix)]
fn read_available(s: &mut Wire, b: &mut [u8]) -> io::Result<usize> {
    s.read(b)
}

fn encode(op: u32, payload: &Value) -> io::Result<Vec<u8>> {
    let data = serde_json::to_vec(payload)?;
    if data.len() > MAX {
        return Err(bad("oversized outgoing Discord frame"));
    }
    let mut out = Vec::with_capacity(data.len() + 8);
    out.extend_from_slice(&op.to_le_bytes());
    out.extend_from_slice(&(data.len() as u32).to_le_bytes());
    out.extend(data);
    Ok(out)
}
fn next(buf: &mut Vec<u8>) -> io::Result<Option<(u32, Value)>> {
    if buf.len() < 8 {
        return Ok(None);
    }
    let n = u32::from_le_bytes(buf[4..8].try_into().unwrap()) as usize;
    if n > MAX {
        return Err(bad("oversized Discord frame"));
    }
    if buf.len() < 8 + n {
        return Ok(None);
    }
    let op = u32::from_le_bytes(buf[..4].try_into().unwrap());
    let v = serde_json::from_slice(&buf[8..8 + n])?;
    buf.drain(..8 + n);
    Ok(Some((op, v)))
}
pub(super) struct Session {
    wire: Wire,
    buf: Vec<u8>,
    nonce: u64,
}
impl Session {
    pub fn connect(id: &str) -> io::Result<Self> {
        Self::handshake(open()?, id)
    }
    fn handshake(wire: Wire, id: &str) -> io::Result<Self> {
        let mut s = Self {
            wire,
            buf: Vec::new(),
            nonce: 0,
        };
        s.send(0, &json!({"v":1,"client_id":id}))?;
        s.wait(|v| v["cmd"] == "DISPATCH" && v["evt"] == "READY")?;
        Ok(s)
    }
    fn send(&mut self, op: u32, v: &Value) -> io::Result<()> {
        let data = encode(op, v)?;
        let mut pos = 0;
        let start = Instant::now();
        while pos < data.len() {
            match self.wire.write(&data[pos..]) {
                Ok(0) => return Err(ErrorKind::WriteZero.into()),
                Ok(n) => pos += n,
                Err(e) if e.kind() == ErrorKind::Interrupted => {}
                Err(e) if e.kind() == ErrorKind::WouldBlock && start.elapsed() < WAIT => {
                    std::thread::sleep(Duration::from_millis(10))
                }
                Err(e) => return Err(e),
            }
        }
        Ok(())
    }
    fn receive(&mut self) -> io::Result<Option<Value>> {
        let mut b = [0u8; 4096];
        for _ in 0..32 {
            if let Some((op, v)) = next(&mut self.buf)? {
                match op {
                    1 if v["evt"] == "ERROR" => return Err(bad("Discord rejected activity")),
                    1 => return Ok(Some(v)),
                    2 => return Err(ErrorKind::ConnectionAborted.into()),
                    3 => self.send(4, &v)?,
                    4 => {}
                    _ => return Err(bad("unexpected Discord opcode")),
                }
                continue;
            }
            match read_available(&mut self.wire, &mut b) {
                Ok(0) => return Err(ErrorKind::UnexpectedEof.into()),
                Ok(n) => self.buf.extend_from_slice(&b[..n]),
                Err(e) if e.kind() == ErrorKind::WouldBlock => return Ok(None),
                Err(e) if e.kind() == ErrorKind::Interrupted => {}
                Err(e) => return Err(e),
            }
        }
        Ok(None)
    }
    fn wait(&mut self, test: impl Fn(&Value) -> bool) -> io::Result<()> {
        let t = Instant::now();
        while t.elapsed() < WAIT {
            if self.receive()?.as_ref().is_some_and(&test) {
                return Ok(());
            }
            std::thread::sleep(Duration::from_millis(15))
        }
        Err(ErrorKind::TimedOut.into())
    }
    pub fn poll(&mut self) -> io::Result<()> {
        self.receive().map(|_| ())
    }
    pub fn set(&mut self, activity: Value) -> io::Result<()> {
        self.nonce += 1;
        let nonce = self.nonce.to_string();
        self.send(1,&json!({"cmd":"SET_ACTIVITY","args":{"pid":std::process::id(),"activity":activity},"nonce":nonce}))?;
        self.wait(|v| v["cmd"] == "SET_ACTIVITY" && v["nonce"] == nonce)
    }
    pub fn clear(&mut self) -> io::Result<()> {
        self.nonce += 1;
        self.send(1,&json!({"cmd":"SET_ACTIVITY","args":{"pid":std::process::id(),"activity":null},"nonce":self.nonce.to_string()}))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fragmented_and_coalesced_frames() {
        let a = encode(1, &json!({"evt":"READY"})).unwrap();
        let b = encode(3, &json!({"ping":2})).unwrap();
        let mut buf = a[..7].to_vec();
        assert!(next(&mut buf).unwrap().is_none());
        buf.extend_from_slice(&a[7..]);
        buf.extend(b);
        assert_eq!(next(&mut buf).unwrap().unwrap().1["evt"], "READY");
        assert_eq!(next(&mut buf).unwrap().unwrap().0, 3);
        assert!(buf.is_empty());
    }
    #[test]
    fn rejects_oversized_frame_before_buffering_body() {
        let mut buf = vec![1, 0, 0, 0, 255, 255, 255, 127];
        assert!(next(&mut buf).is_err());
    }
    // Talks only to a disposable fake peer; never to Discord or anyone's profile.
    #[test]
    fn real_transport_ready_ping_set_and_clear() {
        #[cfg(windows)]
        let (client, server) = {
            use std::ffi::c_void;
            use std::os::windows::ffi::OsStrExt;
            use std::os::windows::io::FromRawHandle;
            #[link(name = "kernel32")]
            unsafe extern "system" {
                fn CreateNamedPipeW(
                    n: *const u16,
                    a: u32,
                    m: u32,
                    i: u32,
                    o: u32,
                    b: u32,
                    t: u32,
                    s: *mut c_void,
                ) -> *mut c_void;
                fn ConnectNamedPipe(h: *mut c_void, o: *mut c_void) -> i32;
            }
            let name = format!(r"\\.\pipe\tonebox-presence-test-{}", std::process::id());
            let wide: Vec<_> = std::ffi::OsStr::new(&name)
                .encode_wide()
                .chain(Some(0))
                .collect();
            let raw = unsafe {
                CreateNamedPipeW(
                    wide.as_ptr(),
                    3,
                    0,
                    1,
                    8192,
                    8192,
                    1000,
                    std::ptr::null_mut(),
                )
            };
            assert_ne!(raw as isize, -1);
            let srv = unsafe { std::fs::File::from_raw_handle(raw) };
            let cl = std::fs::OpenOptions::new()
                .read(true)
                .write(true)
                .open(name)
                .unwrap();
            let ok = unsafe { ConnectNamedPipe(raw, std::ptr::null_mut()) };
            assert!(ok != 0 || io::Error::last_os_error().raw_os_error() == Some(535));
            (cl, srv)
        };
        #[cfg(unix)]
        let (client, server) = {
            let (c, s) = Wire::pair().unwrap();
            c.set_nonblocking(true).unwrap();
            (c, s)
        };
        let th = std::thread::spawn(move || {
            let mut s = server;
            fn read_frame(r: &mut impl Read) -> (u32, Value) {
                let mut hdr = [0; 8];
                r.read_exact(&mut hdr).unwrap();
                let n = u32::from_le_bytes(hdr[4..8].try_into().unwrap()) as usize;
                assert!(n < MAX);
                let mut b = vec![0; n];
                r.read_exact(&mut b).unwrap();
                (
                    u32::from_le_bytes(hdr[..4].try_into().unwrap()),
                    serde_json::from_slice(&b).unwrap(),
                )
            }
            let (op, hs) = read_frame(&mut s);
            assert_eq!((op, &hs["client_id"]), (0, &json!("123456789012345678")));
            s.write_all(&encode(3, &json!({"hello":1})).unwrap())
                .unwrap();
            assert_eq!(read_frame(&mut s), (4, json!({"hello":1})));
            s.write_all(&encode(1, &json!({"cmd":"DISPATCH","evt":"READY"})).unwrap())
                .unwrap();
            let (_, set) = read_frame(&mut s);
            assert_eq!(set["args"]["activity"]["type"], 2);
            s.write_all(&encode(1, &json!({"cmd":"SET_ACTIVITY","nonce":set["nonce"]})).unwrap())
                .unwrap();
            assert_eq!(read_frame(&mut s).1["args"]["activity"], Value::Null);
        });
        let mut sess = Session::handshake(client, "123456789012345678").unwrap();
        sess.set(json!({"type":2})).unwrap();
        sess.clear().unwrap();
        th.join().unwrap()
    }
}
