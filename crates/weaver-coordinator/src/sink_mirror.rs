//! Test-only: a record's sink as the enter takes it, shared by the unit
//! tests (`crate::scratch`) and the integration tests that stand a service,
//! which include this file by path.

/// **A record's sink as the enter takes it, a connected stream socket**
/// (`weaver-admin-coordinator-contract` section 6), standing in for the
/// weaver-admin service: its far end is copied by a thread of its own into a
/// file at `path`, made afresh, which [`read_sink`] reads back once every
/// byte written has been copied. Answers the near end, the recorder's sink.
pub fn mirrored_sink(path: &std::path::Path) -> std::os::fd::OwnedFd {
    let (near, far) = std::os::unix::net::UnixStream::pair().expect("a sink pair");
    let _ = std::fs::remove_file(path);
    let file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .expect("the mirror's file, made afresh");
    let mirror = std::sync::Arc::new(Mirror {
        far,
        file: std::sync::Mutex::new(file),
    });
    mirrors()
        .lock()
        .expect("the mirrors")
        .insert(path.to_path_buf(), std::sync::Arc::clone(&mirror));
    // **The entry goes when the copy ends** (CodeRabbit on #844), every byte
    // copied by then, so the mirror's socket and file are let go rather than
    // held until the test process exits. A path made again since names a new
    // mirror, which stays.
    let at = path.to_path_buf();
    std::thread::spawn(move || {
        mirror.copy();
        let mut mirrors = mirrors().lock().expect("the mirrors");
        if mirrors
            .get(&at)
            .is_some_and(|m| std::sync::Arc::ptr_eq(m, &mirror))
        {
            mirrors.remove(&at);
        }
    });
    std::os::fd::OwnedFd::from(near)
}

/// The sink at `path` read back: a mirrored sink once its copy has caught
/// up with every byte written, any other file as it stands.
pub fn read_sink(path: &std::path::Path) -> std::io::Result<String> {
    let mirror = mirrors().lock().expect("the mirrors").get(path).cloned();
    if let Some(mirror) = mirror {
        mirror.settle();
    }
    std::fs::read_to_string(path)
}

/// The service's end of the mirrored sink at `path`, for a test to write
/// as the service writes: what it sends, the sink's holder reads.
#[allow(dead_code)]
pub fn sink_service(path: &std::path::Path) -> std::os::unix::net::UnixStream {
    let mirror = mirrors().lock().expect("the mirrors").get(path).cloned();
    mirror
        .expect("a mirrored sink at the path")
        .far
        .try_clone()
        .expect("the service's end")
}

struct Mirror {
    far: std::os::unix::net::UnixStream,
    file: std::sync::Mutex<std::fs::File>,
}

impl Mirror {
    /// Copies until the near end and every duplicate of it close. **A read
    /// and its write happen under the file's lock**, so a settle that finds
    /// nothing waiting while it holds the lock finds the file complete.
    fn copy(&self) {
        use nix::errno::Errno;
        use nix::poll::{PollFd, PollFlags, PollTimeout, poll};
        use nix::sys::socket::{MsgFlags, recv};
        use std::io::Write as _;
        use std::os::fd::{AsFd as _, AsRawFd as _};
        let mut chunk = [0u8; 65536];
        loop {
            let mut fds = [PollFd::new(self.far.as_fd(), PollFlags::POLLIN)];
            match poll(&mut fds, PollTimeout::NONE) {
                Ok(_) | Err(Errno::EINTR) => {}
                Err(_) => return,
            }
            let mut file = self.file.lock().expect("the mirror's file");
            match recv(self.far.as_raw_fd(), &mut chunk, MsgFlags::MSG_DONTWAIT) {
                Ok(0) => return,
                Ok(read) => file.write_all(&chunk[..read]).expect("the mirror writes"),
                Err(Errno::EAGAIN | Errno::EINTR) => {}
                Err(_) => return,
            }
        }
    }

    /// Waits, up to ten seconds, until nothing written waits uncopied.
    fn settle(&self) {
        use nix::sys::socket::{MsgFlags, recv};
        use std::os::fd::AsRawFd as _;
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
        loop {
            let file = self.file.lock().expect("the mirror's file");
            let mut byte = [0u8; 1];
            let waiting = recv(
                self.far.as_raw_fd(),
                &mut byte,
                MsgFlags::MSG_PEEK | MsgFlags::MSG_DONTWAIT,
            )
            .is_ok_and(|read| read > 0);
            drop(file);
            if !waiting || std::time::Instant::now() > deadline {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
    }
}

type Mirrors =
    std::sync::Mutex<std::collections::HashMap<std::path::PathBuf, std::sync::Arc<Mirror>>>;

fn mirrors() -> &'static Mirrors {
    static MIRRORS: std::sync::OnceLock<Mirrors> = std::sync::OnceLock::new();
    MIRRORS.get_or_init(Default::default)
}
