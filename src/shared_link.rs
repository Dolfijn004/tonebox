use std::{
    fs,
    io::{self, Read, Write},
    net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream},
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    time::{Duration, Instant},
};

/// The only value allowed across launch, instance handoff and playback boundaries.
#[derive(Clone, Eq, PartialEq)]
pub struct Track(String);
impl std::fmt::Debug for Track {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Track(<private>)")
    }
}
impl Track {
    pub fn id(&self) -> &str {
        &self.0
    }
    pub fn from_id(id: &str) -> Option<Self> {
        (id.len() == 22 && id.bytes().all(|c| c.is_ascii_alphanumeric()))
            .then(|| Self(id.to_owned()))
    }
    pub fn from_uri(uri: &str) -> Option<Self> {
        Self::from_id(uri.strip_prefix("tonebox://play/track/")?)
    }
    pub fn spotify_uri(&self) -> String {
        format!("spotify:track:{}", self.0)
    }
    pub fn spotify_url(&self) -> String {
        format!("https://open.spotify.com/track/{}", self.0)
    }
    pub fn landing(&self) -> String {
        format!("https://tovie.it.com/tonebox/play/#track={}", self.0)
    }
}
pub fn launch_arg(args: &[String]) -> Result<Option<Track>, ()> {
    // When launched by either handler, NEVER process other command-line switches.
    if args
        .iter()
        .any(|a| a == "--open-link" || a.to_ascii_lowercase().starts_with("tonebox:"))
    {
        let uri = match args {
            [flag, url] if flag == "--open-link" => url,
            [url] => url,
            _ => return Err(()),
        };
        return Track::from_uri(uri).map(Some).ok_or(());
    }
    Ok(None)
}
fn invalid() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, "Invalid ToneBox handoff")
}
fn endpoint() -> io::Result<PathBuf> {
    let base = dirs::data_local_dir().ok_or_else(invalid)?;
    Ok(base.join("tonebox").join("link-runtime"))
}
const DEADLINE: Duration = Duration::from_secs(16);
const HOP: Duration = Duration::from_millis(650);
#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub enum Outcome {
    Accepted,
    Ad,
    Unavailable,
}
#[derive(Clone, Debug)]
pub struct Ticket(Arc<AtomicBool>);
impl Ticket {
    fn new() -> Self {
        Self(Arc::new(AtomicBool::new(true)))
    }
    pub fn current(&self) -> bool {
        self.0.load(Ordering::Acquire)
    }
    pub fn same(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}
pub struct Pending {
    pub track: Track,
    pub until: Instant,
    pub sent: bool,
    pub attempted_boot: bool,
    pub ticket: Ticket,
}
impl Drop for Pending {
    fn drop(&mut self) {
        self.ticket.0.store(false, Ordering::Release);
    }
}
impl Pending {
    pub fn new(track: Track) -> Self {
        Self {
            track,
            until: Instant::now() + DEADLINE,
            sent: false,
            attempted_boot: false,
            ticket: Ticket::new(),
        }
    }
}
/// A loopback-only exchange. The private file contains only a port and a fresh 256-bit capability,
/// never a track or playback history. Both peers prove possession *before* any ID is sent.
pub struct Receiver {
    pub inbox: mpsc::Receiver<Track>,
    stop: Arc<AtomicBool>,
    port: u16,
    descriptor: PathBuf,
}
impl Drop for Receiver {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        let _ = TcpStream::connect_timeout(&address(self.port), HOP);
        // Only this instance owns this file; don't tear down a successor.
        if fs::read(&self.descriptor)
            .ok()
            .and_then(|b| b.get(..2).map(|p| [p[0], p[1]]))
            == Some(self.port.to_be_bytes())
        {
            let _ = fs::remove_file(&self.descriptor);
        }
    }
}
fn address(port: u16) -> SocketAddr {
    SocketAddr::from((Ipv4Addr::LOCALHOST, port))
}
fn configure(s: &TcpStream) -> io::Result<()> {
    s.set_read_timeout(Some(HOP))?;
    s.set_write_timeout(Some(HOP))?;
    s.set_nodelay(true)
}
fn serve(
    mut s: TcpStream,
    key: &[u8; 32],
    tx: &mpsc::SyncSender<Track>,
    wake: &impl Fn(),
) -> io::Result<()> {
    configure(&s)?;
    let mut hello = [0; 20];
    s.read_exact(&mut hello)?;
    if &hello[..4] != b"TB01" || hello[4..] != key[..16] {
        return Err(invalid());
    }
    s.write_all(&key[16..])?;
    let mut id = [0; 22];
    s.read_exact(&mut id)?;
    let t = Track::from_id(std::str::from_utf8(&id).map_err(|_| invalid())?).ok_or_else(invalid)?;
    tx.try_send(t).map_err(|_| invalid())?;
    wake();
    s.write_all(b"Y")
}
impl Receiver {
    pub fn start(wake: impl Fn() + Send + 'static) -> io::Result<Self> {
        Self::at(&endpoint()?, wake)
    }
    fn at(dir: &Path, wake: impl Fn() + Send + 'static) -> io::Result<Self> {
        fs::create_dir_all(dir)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(dir, fs::Permissions::from_mode(0o700))?;
        }
        let listener = TcpListener::bind(address(0))?;
        let port = listener.local_addr()?.port();
        let mut key = [0; 32];
        getrandom::fill(&mut key).map_err(|_| io::Error::other("OS random unavailable"))?;
        let descriptor = dir.join("instance");
        let tmp = dir.join(format!("{}.new", std::process::id()));
        let mut opts = fs::OpenOptions::new();
        opts.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            opts.mode(0o600);
        }
        let mut f = opts.open(&tmp)?;
        f.write_all(&port.to_be_bytes())?;
        f.write_all(&key)?;
        drop(f);
        // Windows can't rename over the descriptor left by a crashed process.
        if descriptor.exists() {
            fs::remove_file(&descriptor)?
        }
        fs::rename(&tmp, &descriptor)?;
        let (tx, inbox) = mpsc::sync_channel(4);
        let stop = Arc::new(AtomicBool::new(false));
        let running = stop.clone();
        let recv = Self {
            inbox,
            stop,
            port,
            descriptor,
        };
        std::thread::Builder::new()
            .name("tonebox-link".into())
            .spawn(move || {
                for stream in listener.incoming() {
                    if running.load(Ordering::Acquire) {
                        break;
                    }
                    if let Ok(s) = stream {
                        let _ = serve(s, &key, &tx, &wake);
                    } else {
                        break;
                    }
                }
            })?;
        Ok(recv)
    }
}
fn forward_at(dir: &Path, track: &Track) -> io::Result<()> {
    let b = fs::read(dir.join("instance"))?;
    if b.len() != 34 {
        return Err(invalid());
    }
    let mut s = TcpStream::connect_timeout(&address(u16::from_be_bytes([b[0], b[1]])), HOP)?;
    configure(&s)?;
    s.write_all(b"TB01")?;
    s.write_all(&b[2..18])?;
    let mut proof = [0; 16];
    s.read_exact(&mut proof)?;
    if proof != b[18..] {
        return Err(invalid());
    }
    s.write_all(track.0.as_bytes())?;
    let mut ack = [0];
    s.read_exact(&mut ack)?;
    if ack != *b"Y" {
        return Err(invalid());
    }
    Ok(())
}
pub fn forward(track: &Track) -> io::Result<()> {
    let path = endpoint()?;
    let until = Instant::now() + Duration::from_secs(4);
    loop {
        match forward_at(&path, track) {
            Err(e)
                if Instant::now() < until
                    && matches!(
                        e.kind(),
                        io::ErrorKind::NotFound | io::ErrorKind::ConnectionRefused
                    ) =>
            {
                std::thread::sleep(Duration::from_millis(120))
            }
            result => return result,
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    const ID: &str = "0123456789abcdefghijAB";
    fn track() -> Track {
        Track::from_id(ID).unwrap()
    }
    fn tmp() -> PathBuf {
        let mut b = [0; 8];
        getrandom::fill(&mut b).unwrap();
        std::env::temp_dir().join(format!("tonebox-link-test-{}", u64::from_le_bytes(b)))
    }
    #[test]
    fn cold_launch_protocol_and_canonical_links() {
        let uri = format!("tonebox://play/track/{ID}");
        for v in [vec![uri.clone()], vec!["--open-link".into(), uri.clone()]] {
            let t = launch_arg(&v).unwrap().unwrap();
            assert_eq!(t, track());
            assert_eq!(t.spotify_uri(), format!("spotify:track:{ID}"));
            assert_eq!(
                t.spotify_url(),
                format!("https://open.spotify.com/track/{ID}")
            );
            assert_eq!(
                t.landing(),
                format!("https://tovie.it.com/tonebox/play/#track={ID}")
            );
        }
        assert_eq!(launch_arg(&[]), Ok(None));
        assert_eq!(
            launch_arg(&["--screenshot".into(), "example.png".into()]),
            Ok(None)
        );
    }
    #[test]
    fn invalid_launches_do_not_enable_other_commands() {
        let prefix = "tonebox://play/track/";
        let good = format!("{prefix}{ID}");
        for input in [
            "",
            "spotify:track:0123456789abcdefghijAB",
            "https://example.org/",
            "tonebox://evil/path",
            "tonebox://play/track/",
            "ToNeBoX://play/track/0123456789abcdefghijAB",
            &format!("{good}/"),
            &format!("{good}?url=https://example.com"),
            &format!("{good}#x"),
            &format!("{good}\n"),
            &format!("{prefix}%2F"),
            &format!("{prefix}../{ID}"),
            &format!("{prefix}{ID}\" --screenshot foo"),
        ] {
            assert!(
                launch_arg(&["--open-link".into(), input.into()]).is_err(),
                "{input:?}"
            );
        }
        assert!(
            launch_arg(&[
                "--open-link".into(),
                good,
                "--screenshot".into(),
                "x".into()
            ])
            .is_err()
        );
    }
    #[test]
    fn link_child_process() {
        let Some(dir) = std::env::var_os("TONEBOX_TEST_HANDOFF_DIR") else {
            return;
        };
        let uri = std::env::var("TONEBOX_TEST_HANDOFF_URI").unwrap();
        let t = launch_arg(&["--open-link".into(), uri]).unwrap().unwrap();
        forward_at(Path::new(&dir), &t).unwrap();
    }
    #[test]
    fn genuine_two_process_existing_instance_handoff() {
        let dir = tmp();
        let receiver = Receiver::at(&dir, || {}).unwrap();
        let child = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "shared_link::tests::link_child_process"])
            .env("TONEBOX_TEST_HANDOFF_DIR", &dir)
            .env(
                "TONEBOX_TEST_HANDOFF_URI",
                format!("tonebox://play/track/{ID}"),
            )
            .output()
            .unwrap();
        assert!(
            child.status.success(),
            "{}",
            String::from_utf8_lossy(&child.stderr)
        );
        assert_eq!(
            receiver.inbox.recv_timeout(Duration::from_secs(2)).unwrap(),
            track()
        );
        let addr = fs::read(dir.join("instance")).unwrap();
        assert_eq!(addr.len(), 34);
        assert!(!addr.windows(22).any(|s| s == ID.as_bytes()));
        drop(receiver);
        assert!(!dir.join("instance").exists());
        fs::remove_dir(&dir).unwrap();
    }
    #[test]
    fn no_running_instance_or_wrong_proof_never_writes_or_plays() {
        let dir = tmp();
        assert!(forward_at(&dir, &track()).is_err());
        let receiver = Receiver::at(&dir, || {}).unwrap();
        let path = dir.join("instance");
        let orig = fs::read(&path).unwrap();
        let mut wrong = orig.clone();
        wrong[33] ^= 0xff;
        fs::write(&path, wrong).unwrap();
        assert!(forward_at(&dir, &track()).is_err());
        assert!(receiver.inbox.try_recv().is_err());
        fs::write(&path, orig).unwrap();
        forward_at(&dir, &track()).unwrap();
        assert_eq!(receiver.inbox.recv_timeout(HOP).unwrap(), track());
        drop(receiver);
        fs::remove_dir(&dir).unwrap();
    }
}
