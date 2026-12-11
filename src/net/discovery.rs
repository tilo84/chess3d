use std::net::UdpSocket;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use crate::net::protocol::Announce;

pub const DISCOVERY_PORT: u16 = 42424;
pub const MAGIC: &str = "CHESS3D";
const DISCOVER_MSG: &[u8] = b"CHESS3D-DISCOVER";

pub struct HostDiscovery {
    pub udp_port: u16,
    stop: Arc<AtomicBool>,
    handle: Option<JoinHandle<()>>,
}

impl HostDiscovery {
    pub fn start(name: String, tcp_port: u16, color: String, udp_port: u16) -> std::io::Result<Self> {
        let sock = UdpSocket::bind(("0.0.0.0", udp_port))?;
        sock.set_broadcast(true)?;
        let actual_port = sock.local_addr()?.port();
        let stop = Arc::new(AtomicBool::new(false));
        let stop_clone = stop.clone();
        let handle = thread::spawn(move || {
            let mut buf = [0u8; 1024];
            while !stop_clone.load(Ordering::Relaxed) {
                let _ = sock.set_read_timeout(Some(Duration::from_millis(200)));
                match sock.recv_from(&mut buf) {
                    Ok((n, addr)) => {
                        if n >= DISCOVER_MSG.len() && &buf[..DISCOVER_MSG.len()] == DISCOVER_MSG {
                            let announce = Announce {
                                magic: MAGIC.to_string(),
                                name: name.clone(),
                                port: tcp_port,
                                color: color.clone(),
                            };
                            if let Ok(json) = serde_json::to_string(&announce) {
                                let _ = sock.send_to(json.as_bytes(), addr);
                            }
                        }
                    }
                    Err(_) => continue,
                }
            }
        });
        Ok(Self {
            udp_port: actual_port,
            stop,
            handle: Some(handle),
        })
    }

    pub fn shutdown(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(h) = self.handle.take() {
            let _ = h.join();
        }
    }
}

pub fn discover(target: &str, port: u16, timeout_ms: u64) -> Vec<(Announce, String)> {
    let mut out: Vec<(Announce, String)> = Vec::new();
    let Ok(sock) = UdpSocket::bind(("0.0.0.0", 0)) else {
        return out;
    };
    let _ = sock.set_broadcast(true);
    if sock.send_to(DISCOVER_MSG, (target, port)).is_err() {
        return out;
    }
    let deadline = Instant::now() + Duration::from_millis(timeout_ms);
    let mut buf = [0u8; 1024];
    while Instant::now() < deadline {
        let _ = sock.set_read_timeout(Some(Duration::from_millis(100)));
        match sock.recv_from(&mut buf) {
            Ok((n, addr)) => {
                if let Ok(announce) = serde_json::from_slice::<Announce>(&buf[..n]) {
                    if announce.magic == MAGIC
                        && !out.iter().any(|(a, _)| a.port == announce.port)
                    {
                        out.push((announce, addr.ip().to_string()));
                    }
                }
            }
            Err(_) => continue,
        }
    }
    out
}