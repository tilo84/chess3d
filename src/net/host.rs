use std::io;
use std::net::TcpListener;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::Duration;

use crate::net::io::{is_timeout, write_msg, LineReader};
use crate::net::protocol::{ClientMsg, HostMsg};

#[derive(Debug)]
pub enum HostCmd {
    Send(HostMsg),
    Shutdown,
}

#[derive(Debug)]
pub enum HostEvent {
    ClientJoined { name: String },
    GuestMessage(ClientMsg),
    Disconnected,
}

pub struct HostSession {
    pub events: Receiver<HostEvent>,
    pub cmds: Sender<HostCmd>,
    pub listener_port: u16,
    stop: Arc<AtomicBool>,
    handle: Option<JoinHandle<()>>,
}

impl HostSession {
    pub fn spawn(listener: TcpListener) -> io::Result<Self> {
        let port = listener.local_addr()?.port();
        let (event_tx, event_rx) = mpsc::channel();
        let (cmd_tx, cmd_rx) = mpsc::channel();
        let stop = Arc::new(AtomicBool::new(false));
        let stop_clone = stop.clone();
        let handle = thread::spawn(move || {
            if let Err(e) = run_host(listener, event_tx, cmd_rx, stop_clone) {
                eprintln!("host thread error: {e}");
            }
        });
        Ok(Self {
            events: event_rx,
            cmds: cmd_tx,
            listener_port: port,
            stop,
            handle: Some(handle),
        })
    }

    pub fn shutdown(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        let _ = self.cmds.send(HostCmd::Shutdown);
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
    }
}

fn run_host(
    listener: TcpListener,
    event_tx: Sender<HostEvent>,
    cmd_rx: Receiver<HostCmd>,
    stop: Arc<AtomicBool>,
) -> io::Result<()> {
    listener.set_nonblocking(true)?;
    let mut stream = loop {
        if stop.load(Ordering::Relaxed) {
            return Ok(());
        }
        match listener.accept() {
            Ok((s, _addr)) => break s,
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => {
                thread::sleep(Duration::from_millis(50));
            }
            Err(e) => return Err(e),
        }
    };
    listener.set_nonblocking(false)?;
    stream.set_read_timeout(Some(Duration::from_millis(100)))?;
    stream.set_nodelay(true)?;

    let mut reader = LineReader::new();
    let hello = match reader.read_line(&mut stream)? {
        Some(line) => line,
        None => return Ok(()),
    };
    match serde_json::from_str::<ClientMsg>(&hello) {
        Ok(ClientMsg::Hello { name }) => {
            let _ = event_tx.send(HostEvent::ClientJoined { name });
        }
        _ => {
            let _ = event_tx.send(HostEvent::Disconnected);
            return Ok(());
        }
    }

    let mut shutting_down = false;
    while !shutting_down && !stop.load(Ordering::Relaxed) {
        while let Ok(cmd) = cmd_rx.try_recv() {
            match cmd {
                HostCmd::Send(msg) => {
                    if write_msg(&mut stream, &msg).is_err() {
                        let _ = event_tx.send(HostEvent::Disconnected);
                        shutting_down = true;
                        break;
                    }
                }
                HostCmd::Shutdown => {
                    shutting_down = true;
                    break;
                }
            }
        }
        if shutting_down {
            break;
        }
        match reader.read_line(&mut stream) {
            Ok(Some(line)) => match serde_json::from_str::<ClientMsg>(&line) {
                Ok(msg) => {
                    let _ = event_tx.send(HostEvent::GuestMessage(msg));
                }
                Err(_) => {}
            },
            Ok(None) => {}
            Err(e) if is_timeout(&e) => {}
            Err(_) => {
                let _ = event_tx.send(HostEvent::Disconnected);
                break;
            }
        }
    }
    Ok(())
}