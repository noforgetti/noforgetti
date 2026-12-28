//! One Noforgetti per user. A second start (from the Start menu, a double-click on a `.nflicense` or on an
//! audio file) hands its request to the running app over a local socket and exits, so files always land in
//! the one window that is already there.

use interprocess::local_socket::{ConnectOptions, GenericNamespaced, ListenerOptions, ToNsName as _, traits::*};
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq)]
pub enum Request {
    /// Bring the window forward.
    Show,
    /// Started at sign-in: the app rests in the tray, and one that runs already is left alone.
    Rest,
    /// Files to open: licence files are loaded, audio and video files transcribed.
    Open(Vec<PathBuf>),
    /// The installer or updater asks the running app to end (not while it records).
    Quit,
    /// The command line: `--start-recording`, `--stop-recording`, `--toggle-recording`, `--show-live`.
    StartRecording,
    StopRecording,
    ToggleRecording,
    ShowLive,
}

impl Request {
    pub fn from_args(args: &[String]) -> Self {
        // As whole paths: the app that runs already works in another folder.
        let whole = |file: &String| std::path::absolute(file).unwrap_or_else(|_| PathBuf::from(file));
        let files: Vec<PathBuf> = args.iter().skip(1).filter(|a| !a.starts_with("--")).map(whole).filter(|p| p.exists()).collect();
        if !files.is_empty() {
            Request::Open(files)
        } else if args.iter().any(|a| a == "--tray") {
            Request::Rest
        } else {
            Request::Show
        }
    }

    fn encode(&self) -> String {
        match self {
            Request::Show => "show".into(),
            Request::Rest => String::new(),
            Request::Open(files) => format!("open\t{}", files.iter().map(|f| f.display().to_string()).collect::<Vec<_>>().join("\t")),
            Request::Quit => "quit".into(),
            Request::StartRecording => "start".into(),
            Request::StopRecording => "stop".into(),
            Request::ToggleRecording => "toggle".into(),
            Request::ShowLive => "live".into(),
        }
    }

    /// None for a line that asks for nothing: `is_running` connects and hangs up again, `Rest` is empty.
    fn decode(line: &str) -> Option<Self> {
        let mut parts = line.trim_end().split('\t');
        match parts.next() {
            Some("show") => Some(Request::Show),
            Some("open") => Some(Request::Open(parts.map(PathBuf::from).collect())),
            Some("quit") => Some(Request::Quit),
            Some("start") => Some(Request::StartRecording),
            Some("stop") => Some(Request::StopRecording),
            Some("toggle") => Some(Request::ToggleRecording),
            Some("live") => Some(Request::ShowLive),
            _ => None,
        }
    }
}

/// The socket name is per user: on a terminal server several people run Noforgetti on one machine.
/// A test app with its own `NOFORGETTI_DATA_DIR` gets its own socket, so parallel test apps (and a test
/// install) never hand over to, or quit, each other.
fn name() -> String {
    use std::hash::{Hash, Hasher};
    let user = std::env::var("USERNAME").or_else(|_| std::env::var("USER")).unwrap_or_default();
    let user: String = user.chars().filter(|c| c.is_ascii_alphanumeric()).collect();
    match std::env::var("NOFORGETTI_DATA_DIR") {
        Ok(dir) if !dir.is_empty() => {
            let mut h = std::collections::hash_map::DefaultHasher::new();
            dir.hash(&mut h);
            format!("noforgetti-{user}-{:x}.sock", h.finish())
        }
        _ => format!("noforgetti-{user}.sock"),
    }
}

/// Windows lets only the program the user just started come to the front. That is this process, which ends at once: it
/// passes the right on, or the running app's window would only blink in the taskbar.
fn let_come_forward() {
    #[cfg(windows)]
    // Safety: a plain call without pointers; a refusal changes nothing.
    unsafe {
        windows_sys::Win32::UI::WindowsAndMessaging::AllowSetForegroundWindow(windows_sys::Win32::UI::WindowsAndMessaging::ASFW_ANY);
    }
}

/// Whether a Noforgetti is running for this user (and instance name).
pub fn is_running() -> bool {
    let Ok(ns) = name().to_ns_name::<GenericNamespaced>() else { return false };
    ConnectOptions::new().name(ns).connect_sync().is_ok()
}

/// Asks the running Noforgetti to end. False when none is running.
pub fn ask_to_quit() -> bool {
    send(&Request::Quit)
}

/// Hands `request` to the running Noforgetti without becoming one. False when none is running.
pub fn send(request: &Request) -> bool {
    let Ok(ns) = name().to_ns_name::<GenericNamespaced>() else { return false };
    match ConnectOptions::new().name(ns).connect_sync() {
        Ok(mut stream) => {
            let_come_forward();
            writeln!(stream, "{}", request.encode()).and_then(|_| stream.flush()).is_ok()
        }
        Err(_) => false,
    }
}

/// Held by one start at a time, until dropped. Without it (a drive that knows no locks) the app starts all the same.
#[cfg(unix)]
fn turn() -> Option<std::fs::File> {
    let dir = noforgetti_core::paths::data_dir();
    std::fs::create_dir_all(&dir).ok()?;
    let file = std::fs::File::create(dir.join("start.lock")).ok()?;
    file.lock().ok()?;
    Some(file)
}

/// Either passes `request` to the running instance (`None`: this process should exit now) or becomes the
/// instance and returns the channel on which later starts arrive.
pub fn claim(request: &Request) -> Option<async_channel::Receiver<Request>> {
    let Ok(ns) = name().to_ns_name::<GenericNamespaced>() else { return Some(async_channel::unbounded().1) };
    // On the Mac whoever finds nobody takes the socket even if its file is there: one start after the other.
    #[cfg(unix)]
    let _turn = turn();
    // Two starts in the same moment (two entries at sign-in) both find nobody: one gets the socket, the other looks again.
    let mut listener = Err(std::io::ErrorKind::AddrInUse.into());
    for _ in 0..10 {
        match ConnectOptions::new().name(ns.clone()).connect_sync() {
            Ok(mut stream) => {
                let_come_forward();
                if writeln!(stream, "{}", request.encode()).and_then(|_| stream.flush()).is_ok() {
                    log::info!("handed the start over to the running Noforgetti");
                    return None;
                }
            }
            Err(e) => log::info!("no running instance ({e})"),
        }
        // Nobody answered. On the Mac the socket is a file, and one that a crash left behind is replaced.
        listener = ListenerOptions::new().name(ns.clone()).try_overwrite(cfg!(unix)).create_sync();
        if listener.is_ok() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(200));
    }
    let (tx, rx) = async_channel::unbounded();
    match listener {
        Ok(listener) => {
            std::thread::Builder::new()
                .name("instance".into())
                .spawn(move || {
                    for conn in listener.incoming().flatten() {
                        // Each on its own: one that connects and says nothing must not keep the others waiting.
                        let tx = tx.clone();
                        std::thread::spawn(move || {
                            let mut line = String::new();
                            if BufReader::new(conn).read_line(&mut line).is_ok()
                                && let Some(request) = Request::decode(&line)
                            {
                                let _ = tx.send_blocking(request);
                            }
                        });
                    }
                })
                .ok();
        }
        // Without the socket the app still works; a second start then opens a second window.
        Err(e) => log::warn!("single-instance socket: {e}"),
    }
    Some(rx)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_second_claim_hands_over() {
        // Its own socket: the installed app (or a test app) may hold the default one on this machine.
        // Safety: the only test of this module that reads the variable; no other thread reads it at this moment.
        unsafe { std::env::set_var("NOFORGETTI_DATA_DIR", std::env::temp_dir().join("noforgetti-instance-test")) };
        let rx = claim(&Request::Show).expect("first claim owns the socket");
        std::thread::sleep(std::time::Duration::from_millis(200));
        assert!(claim(&Request::Open(vec!["x".into()])).is_none(), "second claim must hand over");
        assert_eq!(rx.recv_blocking().unwrap(), Request::Open(vec!["x".into()]));

        // Several at once, as at sign-in: one becomes the app, the others hand over.
        unsafe { std::env::set_var("NOFORGETTI_DATA_DIR", std::env::temp_dir().join(format!("noforgetti-instance-test-{}", std::process::id()))) };
        let starts: Vec<_> = (0..8).map(|_| std::thread::spawn(|| claim(&Request::Show))).collect();
        let running: Vec<_> = starts.into_iter().filter_map(|start| start.join().unwrap()).collect();
        assert_eq!(running.len(), 1);
    }

    #[cfg(unix)]
    #[test]
    fn a_socket_left_by_a_crash_is_replaced() {
        use interprocess::local_socket::{GenericNamespaced, ListenerOptions, ToNsName as _, traits::ListenerExt as _, traits::Listener as _};
        let name = || format!("noforgetti-left-{}.sock", std::process::id()).to_ns_name::<GenericNamespaced>().unwrap();
        let mut left = ListenerOptions::new().name(name()).create_sync().unwrap();
        left.do_not_reclaim_name_on_drop();
        drop(left);
        assert!(ListenerOptions::new().name(name()).create_sync().is_err(), "the file is still there");
        let ours = ListenerOptions::new().name(name()).try_overwrite(true).create_sync().unwrap();
        let _ = ours.incoming();
    }

    #[test]
    fn requests_survive_the_wire() {
        for r in [Request::Show, Request::Quit, Request::StartRecording, Request::StopRecording, Request::ToggleRecording, Request::ShowLive, Request::Open(vec!["C:\\a b\\Lizenz.nflicense".into(), "x.mp3".into()])] {
            assert_eq!(Request::decode(&r.encode()), Some(r));
        }
        assert_eq!(Request::decode(""), None, "a probe that hangs up asks for nothing");
        assert_eq!(Request::decode(&Request::Rest.encode()), None, "a start at sign-in does not open the window of the running app");
        assert_eq!(Request::from_args(&["app".into(), "--tray".into()]), Request::Rest);
    }
}
