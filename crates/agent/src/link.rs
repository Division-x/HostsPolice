//! The pipe to the detector service (ADR-0016 rule 3, ADR-0020), on its own thread.
//!
//! - Connects only to a pipe whose owner is the service's SID ([`pipe::connect_service`],
//!   FX-17); anything else is "service unavailable" and nothing is sent to it.
//! - Sends `Hello`, expects `Hello` first, then decodes frames strictly. Any rejected frame,
//!   another protocol version or the end of the pipe closes the connection; the agent shows
//!   the degraded state and reconnects with a backoff of 1 s doubling to 10 s.
//! - Names the requesting process (F-03) at once, for PIDs of this session only.
//! - Hands events to the UI thread through a bounded queue; a full queue drops and counts, and
//!   the UI reports the count as lost events. At most one wake-up is pending at a time.
use hostspd_core::ipc::{ClientMsg, Error as Frame, Resolution, ServerMsg};
use hostspd_win::{pipe, ui};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, SyncSender, TrySendError, sync_channel};
use std::time::Duration;

/// Events waiting for the UI thread.
const QUEUE: usize = 256;
const BACKOFF_MAX: Duration = Duration::from_secs(10);

#[derive(Debug)]
pub enum Ev {
    /// The service answered `Hello` with this instance.
    Connected(u64),
    /// A resolution and, if readable, the requesting process's image name.
    Resolution(Resolution, Option<String>),
    /// The service lost events, or dropped some of ours.
    Lost,
    /// Not connected (connection failed, ended or was refused).
    Disconnected,
    /// `hosts` changed (F-02): the editor reads it again (AGT-04). No content.
    HostsChanged,
}

/// The UI thread's end.
#[derive(Debug)]
pub struct Link {
    rx: Receiver<Ev>,
    pending: Arc<AtomicBool>,
    overflow: Arc<AtomicU64>,
}

impl Link {
    /// Everything queued. Call from the wake-up.
    pub fn drain(&self) -> Vec<Ev> {
        self.pending.store(false, Ordering::SeqCst);
        self.rx.try_iter().collect()
    }

    /// Events dropped because the queue was full, since start.
    pub fn overflow(&self) -> u64 {
        self.overflow.load(Ordering::SeqCst)
    }
}

struct Tx {
    tx: SyncSender<Ev>,
    pending: Arc<AtomicBool>,
    overflow: Arc<AtomicU64>,
    wake: Box<dyn Fn() + Send>,
}

impl Tx {
    fn send(&self, ev: Ev) {
        if let Err(TrySendError::Full(_)) = self.tx.try_send(ev) {
            self.overflow.fetch_add(1, Ordering::SeqCst);
        }
        if !self.pending.swap(true, Ordering::SeqCst) {
            (self.wake)();
        }
    }
}

/// Starts the thread. `wake` is called (from that thread) when events are waiting.
pub fn start(pipe_name: String, service: String, wake: impl Fn() + Send + 'static) -> Link {
    let (tx, rx) = sync_channel(QUEUE);
    let pending = Arc::new(AtomicBool::new(false));
    let overflow = Arc::new(AtomicU64::new(0));
    let tx = Tx {
        tx,
        pending: pending.clone(),
        overflow: overflow.clone(),
        wake: Box::new(wake),
    };
    // If the thread cannot start, the UI simply never connects: degraded, not silent.
    let _ = std::thread::Builder::new()
        .name("pipe".into())
        .spawn(move || run(&pipe_name, &service, &tx));
    Link {
        rx,
        pending,
        overflow,
    }
}

fn run(pipe_name: &str, service: &str, tx: &Tx) {
    let mut backoff = Duration::from_secs(1);
    let mut said_down = false;
    loop {
        if let Ok(conn) = pipe::connect_service(pipe_name, service) {
            backoff = Duration::from_secs(1);
            said_down = false;
            serve(&conn, tx);
        }
        if !said_down {
            tx.send(Ev::Disconnected);
            said_down = true;
        }
        std::thread::sleep(backoff);
        backoff = (backoff * 2).min(BACKOFF_MAX);
    }
}

/// One connection, until it ends or a frame is rejected.
fn serve(conn: &pipe::Conn, tx: &Tx) {
    let mut hello = Vec::new();
    if ClientMsg::Hello.encode(&mut hello).is_err() || conn.write_all(&hello).is_err() {
        return;
    }
    let mut buf: Vec<u8> = Vec::new();
    let mut chunk = [0u8; 4096];
    let mut greeted = false;
    loop {
        match conn.read(&mut chunk) {
            Ok(n) if n > 0 => buf.extend_from_slice(chunk.get(..n).unwrap_or_default()),
            Ok(_) | Err(_) => return,
        }
        loop {
            match ServerMsg::decode(&buf) {
                Ok((msg, used)) => {
                    buf.drain(..used);
                    match (greeted, msg) {
                        (false, ServerMsg::Hello { instance }) => {
                            greeted = true;
                            tx.send(Ev::Connected(instance));
                        }
                        // Anything before Hello, or a second Hello: protocol error.
                        (false, _) | (true, ServerMsg::Hello { .. }) => return,
                        (true, ServerMsg::Resolution(r)) => {
                            let name = ui::process_name(r.pid);
                            tx.send(Ev::Resolution(r, name));
                        }
                        (true, ServerMsg::EventsLost | ServerMsg::Dropped { .. }) => {
                            tx.send(Ev::Lost);
                        }
                        (true, ServerMsg::HostsChanged) => tx.send(Ev::HostsChanged),
                    }
                }
                // The header is within limits (checked first): wait for the rest.
                Err(Frame::Truncated) => break,
                Err(
                    Frame::Version(_)
                    | Frame::UnknownKind(_)
                    | Frame::Oversize { .. }
                    | Frame::Malformed(_),
                ) => return,
            }
        }
    }
}
