use std::io;
use std::net::TcpStream;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::Duration;

use chess::Color;

use crate::net::io::{is_timeout, write_msg, LineReader};
use crate::net::protocol::{ClientMsg, HostMsg, MoveDto};

#[derive(Debug)]
pub enum ClientCmd {
    Move(MoveDto),
    Resign,
    SyncRequest,
    Shutdown,
}

#[derive(Debug)]
pub enum ClientEvent {
    Welcome {
        host_color: Color,
        moves: Vec<MoveDto>,
    },
    MoveApplied(MoveDto),
    MoveRejected(String),
    GameOver(String),
    Sync {
        fen: String,
        moves: Vec<MoveDto>,
    },
    Disconnected(String),
}

pub struct ClientSession {
    pub events: Receiver<ClientEvent>,
    pub cmds: Sender<ClientCmd>,
    stop: Arc<AtomicBool>,
    handle: Option<JoinHandle<()>>,
}

pub fn parse_color(s: &str) -> Color {
    if s.eq_ignore_ascii_case("black") {
        Color::Black
    } else {
        Color::White
    }
}

impl ClientSession {
    pub fn connect(addr: &str, name: &str) -> io::Result<Self> {
        let mut stream = TcpStream::connect(addr)?;
        stream.set_read_timeout(Some(Duration::from_millis(100)))?;
        stream.set_nodelay(true)?;
        write_msg(&mut stream, &ClientMsg::Hello { name: name.to_string() })?;

        let (event_tx, event_rx) = mpsc::channel();
        let (cmd_tx, cmd_rx) = mpsc::channel();
        let stop = Arc::new(AtomicBool::new(false));
        let stop_clone = stop.clone();
        let tx_err = event_tx.clone();
        let handle = thread::spawn(move || {
            if let Err(e) = run_client(stream, event_tx, cmd_rx, stop_clone) {
                let _ = tx_err.send(ClientEvent::Disconnected(e.to_string()));
            }
        });
        Ok(Self {
            events: event_rx,
            cmds: cmd_tx,
            stop,
            handle: Some(handle),
        })
    }

    pub fn shutdown(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        let _ = self.cmds.send(ClientCmd::Shutdown);
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
    }
}

fn run_client(
    mut stream: TcpStream,
    event_tx: Sender<ClientEvent>,
    cmd_rx: Receiver<ClientCmd>,
    stop: Arc<AtomicBool>,
) -> io::Result<()> {
    let mut reader = LineReader::new();
    let mut shutting_down = false;
    while !shutting_down && !stop.load(Ordering::Relaxed) {
        while let Ok(cmd) = cmd_rx.try_recv() {
            let msg = match cmd {
                ClientCmd::Move(m) => ClientMsg::Move { m },
                ClientCmd::Resign => ClientMsg::Resign,
                ClientCmd::SyncRequest => ClientMsg::SyncRequest,
                ClientCmd::Shutdown => {
                    shutting_down = true;
                    break;
                }
            };
            if write_msg(&mut stream, &msg).is_err() {
                let _ = event_tx.send(ClientEvent::Disconnected("send failed".into()));
                shutting_down = true;
                break;
            }
        }
        if shutting_down {
            break;
        }
        match reader.read_line(&mut stream) {
            Ok(Some(line)) => match serde_json::from_str::<HostMsg>(&line) {
                Ok(HostMsg::Welcome { host_color, moves }) => {
                    let _ = event_tx.send(ClientEvent::Welcome {
                        host_color: parse_color(&host_color),
                        moves,
                    });
                }
                Ok(HostMsg::MoveApplied { m }) => {
                    let _ = event_tx.send(ClientEvent::MoveApplied(m));
                }
                Ok(HostMsg::MoveRejected { reason }) => {
                    let _ = event_tx.send(ClientEvent::MoveRejected(reason));
                }
                Ok(HostMsg::GameOver { result }) => {
                    let _ = event_tx.send(ClientEvent::GameOver(result));
                }
                Ok(HostMsg::Sync { fen, moves }) => {
                    let _ = event_tx.send(ClientEvent::Sync { fen, moves });
                }
                Err(e) => {
                    let _ = event_tx.send(ClientEvent::Disconnected(format!("bad message: {e}")));
                    break;
                }
            },
            Ok(None) => {}
            Err(e) if is_timeout(&e) => {}
            Err(e) => {
                let _ = event_tx.send(ClientEvent::Disconnected(e.to_string()));
                break;
            }
        }
    }
    Ok(())
}