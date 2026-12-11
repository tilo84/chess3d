use chess3d::net::client::{ClientCmd, ClientEvent, ClientSession};
use chess3d::net::discovery::{discover, HostDiscovery, MAGIC};
use chess3d::net::host::{HostCmd, HostEvent, HostSession};
use chess3d::net::protocol::{ClientMsg, HostMsg, MoveDto};
use std::net::TcpListener;
use std::time::Duration;

fn dto() -> MoveDto {
    MoveDto {
        from: "e2".to_string(),
        to: "e4".to_string(),
        promo: None,
    }
}

#[test]
fn client_host_message_roundtrip() {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
    let mut host = HostSession::spawn(listener).expect("host spawn");
    let addr = format!("127.0.0.1:{}", host.listener_port);
    let mut client = ClientSession::connect(&addr, "Tester").expect("connect");

    match host.events.recv_timeout(Duration::from_secs(5)) {
        Ok(HostEvent::ClientJoined { name }) => assert_eq!(name, "Tester"),
        other => panic!("expected join, got {other:?}"),
    }

    let m = dto();
    client
        .cmds
        .send(ClientCmd::Move(m.clone()))
        .expect("send cmd");
    match host.events.recv_timeout(Duration::from_secs(5)) {
        Ok(HostEvent::GuestMessage(ClientMsg::Move { m: got })) => assert_eq!(got, m),
        other => panic!("expected move, got {other:?}"),
    }

    host.cmds
        .send(HostCmd::Send(HostMsg::MoveApplied { m: m.clone() }))
        .expect("send msg");
    match client.events.recv_timeout(Duration::from_secs(5)) {
        Ok(ClientEvent::MoveApplied(got)) => assert_eq!(got, m),
        other => panic!("expected applied, got {other:?}"),
    }

    host.cmds
        .send(HostCmd::Send(HostMsg::GameOver {
            result: "Schachmatt - Weiss gewinnt".to_string(),
        }))
        .expect("send gameover");
    match client.events.recv_timeout(Duration::from_secs(5)) {
        Ok(ClientEvent::GameOver(result)) => assert!(result.contains("Schachmatt")),
        other => panic!("expected gameover, got {other:?}"),
    }

    client.shutdown();
    host.shutdown();
}

#[test]
fn discovery_finds_host() {
    let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
    let tcp_port = listener.local_addr().expect("addr").port();
    drop(listener);
    let mut disc = HostDiscovery::start("TestHost".to_string(), tcp_port, "white".to_string(), 0)
        .expect("discovery start");
    let found = discover("127.0.0.1", disc.udp_port, 1500);
    assert!(!found.is_empty(), "no host announced");
    let (announce, _) = &found[0];
    assert_eq!(announce.magic, MAGIC);
    assert_eq!(announce.name, "TestHost");
    assert_eq!(announce.port, tcp_port);
    assert_eq!(announce.color, "white");
    disc.shutdown();
}

#[test]
fn parse_color_variants() {
    assert_eq!(chess3d::net::client::parse_color("white"), chess::Color::White);
    assert_eq!(chess3d::net::client::parse_color("BLACK"), chess::Color::Black);
}