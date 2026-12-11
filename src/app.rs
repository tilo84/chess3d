use chess::{Board, ChessMove, Color, Game, GameResult, Square};
use rand::rng;
use std::net::TcpListener;

use crate::ai::{best_move_varied, depth_for_difficulty};
use crate::board::world_to_square;
use crate::camera::OrbitCamera;
use crate::game::{
    legal_moves_from, move_from_dto, move_to_dto, result_text, scenario_game, status_line,
};
use crate::net::client::{ClientEvent, ClientSession};
use crate::net::discovery::HostDiscovery;
use crate::net::host::{HostCmd, HostEvent, HostSession};
use crate::net::protocol::{Announce, ClientMsg, HostMsg, MoveDto};
use crate::ui::Button;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Screen {
    MainMenu,
    HostMenu,
    JoinMenu,
    Playing,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Mode {
    Ai { difficulty: u8 },
    Net { hosting: bool },
}

pub struct App {
    pub screen: Screen,
    pub mode: Option<Mode>,
    pub game: Game,
    pub my_color: Color,
    pub selected: Option<Square>,
    pub selected_moves: Vec<ChessMove>,
    pub camera: OrbitCamera,
    pub buttons: Vec<Button>,
    pub status: String,
    pub error: Option<String>,
    pub difficulty: u8,
    pub host_color: Color,
    pub host: Option<HostSession>,
    pub discovery: Option<HostDiscovery>,
    pub guest_name: Option<String>,
    pub connected: bool,
    pub client: Option<ClientSession>,
    pub found: Vec<(Announce, String)>,
    pub move_history: Vec<MoveDto>,
    pub orbiting: bool,
    pub last_mouse: (f32, f32),
    pub width: f32,
    pub height: f32,
}

impl App {
    pub fn new() -> Self {
        Self {
            screen: Screen::MainMenu,
            mode: None,
            game: Game::new(),
            my_color: Color::White,
            selected: None,
            selected_moves: Vec::new(),
            camera: OrbitCamera::new(true),
            buttons: Vec::new(),
            status: String::new(),
            error: None,
            difficulty: 2,
            host_color: Color::White,
            host: None,
            discovery: None,
            guest_name: None,
            connected: false,
            client: None,
            found: Vec::new(),
            move_history: Vec::new(),
            orbiting: false,
            last_mouse: (0.0, 0.0),
            width: 1280.0,
            height: 720.0,
        }
    }

    pub fn board(&self) -> Board {
        self.game.current_position()
    }

    pub fn game_over(&self) -> Option<GameResult> {
        self.game.result()
    }

    pub fn refresh_status(&mut self) {
        self.status = status_line(&self.game);
    }

    pub fn my_turn(&self) -> bool {
        if self.game_over().is_some() {
            return false;
        }
        match self.mode {
            Some(Mode::Ai { .. }) => self.board().side_to_move() == self.my_color,
            Some(Mode::Net { .. }) => self.connected && self.board().side_to_move() == self.my_color,
            None => false,
        }
    }

    pub fn is_my_piece(&self, sq: Square) -> bool {
        match self.board().color_on(sq) {
            Some(c) => c == self.my_color,
            None => false,
        }
    }

    pub fn start_ai_game(&mut self, difficulty: u8) {
        self.mode = Some(Mode::Ai { difficulty });
        self.game = Game::new();
        self.my_color = Color::White;
        self.selected = None;
        self.selected_moves = Vec::new();
        self.move_history = Vec::new();
        self.camera = OrbitCamera::new(true);
        self.error = None;
        self.screen = Screen::Playing;
        self.refresh_status();
    }

    pub fn start_host(&mut self, color: Color) -> Result<(), String> {
        let listener = TcpListener::bind(("127.0.0.1", 0)).map_err(|e| e.to_string())?;
        let port = listener.local_addr().map_err(|e| e.to_string())?.port();
        let session = HostSession::spawn(listener).map_err(|e| e.to_string())?;
        let color_str = if color == Color::White {
            "white".to_string()
        } else {
            "black".to_string()
        };
        let discovery =
            HostDiscovery::start("Chess3D Host".to_string(), port, color_str.clone(), 0)
                .map_err(|e| e.to_string())?;
        self.mode = Some(Mode::Net { hosting: true });
        self.game = Game::new();
        self.my_color = color;
        self.connected = false;
        self.guest_name = None;
        self.move_history = Vec::new();
        self.selected = None;
        self.selected_moves = Vec::new();
        self.camera = OrbitCamera::new(color == Color::White);
        self.error = None;
        self.screen = Screen::Playing;
        self.status = format!("Warte auf Gegner... (Port {port})");
        self.host = Some(session);
        self.discovery = Some(discovery);
        Ok(())
    }

    pub fn start_join(&mut self, addr: String, name: &str) -> Result<(), String> {
        let session = ClientSession::connect(&addr, name).map_err(|e| e.to_string())?;
        self.mode = Some(Mode::Net { hosting: false });
        self.connected = false;
        self.move_history = Vec::new();
        self.selected = None;
        self.selected_moves = Vec::new();
        self.error = None;
        self.screen = Screen::Playing;
        self.status = "Verbinde...".to_string();
        self.client = Some(session);
        Ok(())
    }

    pub fn shutdown_net(&mut self) {
        if let Some(mut d) = self.discovery.take() {
            d.shutdown();
        }
        if let Some(mut h) = self.host.take() {
            h.shutdown();
        }
        if let Some(mut c) = self.client.take() {
            c.shutdown();
        }
        self.connected = false;
    }

    pub fn back_to_menu(&mut self) {
        self.shutdown_net();
        self.mode = None;
        self.screen = Screen::MainMenu;
        self.selected = None;
        self.selected_moves = Vec::new();
        self.error = None;
    }

    pub fn resign(&mut self) {
        match self.mode {
            Some(Mode::Ai { .. }) => {
                self.game.resign(self.my_color);
                self.refresh_status();
            }
            Some(Mode::Net { hosting: true }) => {
                self.game.resign(self.my_color);
                if let (Some(h), Some(result)) = (self.host.as_ref(), self.game.result()) {
                    let _ = h.cmds.send(HostCmd::Send(HostMsg::GameOver {
                        result: result_text(&result).to_string(),
                    }));
                }
                self.refresh_status();
            }
            Some(Mode::Net { hosting: false }) => {
                if let Some(c) = &self.client {
                    let _ = c.cmds.send(crate::net::ClientCmd::Resign);
                }
            }
            None => {}
        }
    }

    fn select_square(&mut self, sq: Square) {
        if self.is_my_piece(sq) {
            self.selected = Some(sq);
            let b = self.board();
            self.selected_moves = legal_moves_from(&b, sq);
        } else {
            self.selected = None;
            self.selected_moves = Vec::new();
        }
    }

    pub fn board_click(&mut self, px: f32, py: f32) {
        if !self.my_turn() {
            return;
        }
        let Some((x, z)) = self
            .camera
            .screen_to_board(px, py, self.width, self.height)
        else {
            return;
        };
        let Some(sq) = world_to_square(x, z) else {
            return;
        };
        if self.selected.is_some() {
            if let Some(m) = self
                .selected_moves
                .iter()
                .find(|mv| mv.get_dest() == sq)
                .cloned()
            {
                self.try_move(m);
                return;
            }
        }
        if self.is_my_piece(sq) {
            self.select_square(sq);
        } else {
            self.selected = None;
            self.selected_moves = Vec::new();
        }
    }

    pub fn try_move(&mut self, m: ChessMove) {
        match self.mode {
            Some(Mode::Ai { .. }) => {
                self.apply_local(m);
                if self.game_over().is_none() {
                    self.ai_response();
                }
            }
            Some(Mode::Net { hosting: false }) => {
                if let Some(c) = &self.client {
                    let _ = c.cmds.send(crate::net::ClientCmd::Move(move_to_dto(&m)));
                }
                self.selected = None;
                self.selected_moves = Vec::new();
            }
            _ => {}
        }
    }

    pub fn apply_local(&mut self, m: ChessMove) {
        let dto = move_to_dto(&m);
        if self.game.make_move(m) {
            self.move_history.push(dto);
            self.selected = None;
            self.selected_moves = Vec::new();
            self.refresh_status();
        }
    }

    pub fn ai_response(&mut self) {
        let Mode::Ai { difficulty } = self.mode.unwrap_or(Mode::Ai { difficulty: 2 }) else {
            return;
        };
        let depth = depth_for_difficulty(difficulty);
        let b = self.board();
        if let Some(m) = best_move_varied(&b, depth, &mut rng()) {
            self.apply_local(m);
        }
    }

    pub fn poll_host(&mut self) {
        let Some(mut host) = self.host.take() else { return };
        let mut events = Vec::new();
        while let Ok(ev) = host.events.try_recv() {
            events.push(ev);
        }
        let mut keep = true;
        for ev in events {
            match ev {
                HostEvent::ClientJoined { name } => {
                    self.guest_name = Some(name.clone());
                    self.connected = true;
                    let welcome = HostMsg::Welcome {
                        host_color: if self.my_color == Color::White {
                            "white".to_string()
                        } else {
                            "black".to_string()
                        },
                        moves: self.move_history.clone(),
                    };
                    let _ = host.cmds.send(HostCmd::Send(welcome));
                    self.status = format!("Gegner verbunden: {name}");
                    self.refresh_status();
                    self.camera = OrbitCamera::new(self.my_color == Color::White);
                }
                HostEvent::GuestMessage(ClientMsg::Move { m }) => {
                    let guest_color = if self.my_color == Color::White {
                        Color::Black
                    } else {
                        Color::White
                    };
                    match move_from_dto(&m) {
                        Some(cm) if self.board().side_to_move() == guest_color => {
                            if self.game.make_move(cm) {
                                self.move_history.push(m.clone());
                                self.refresh_status();
                                let _ = host
                                    .cmds
                                    .send(HostCmd::Send(HostMsg::MoveApplied { m }));
                                if let Some(result) = self.game.result() {
                                    let _ = host.cmds.send(HostCmd::Send(HostMsg::GameOver {
                                        result: result_text(&result).to_string(),
                                    }));
                                }
                            } else {
                                let _ = host.cmds.send(HostCmd::Send(HostMsg::MoveRejected {
                                    reason: "Ungueltiger Zug".to_string(),
                                }));
                            }
                        }
                        _ => {
                            let _ = host.cmds.send(HostCmd::Send(HostMsg::MoveRejected {
                                reason: "Ungueltiger Zug".to_string(),
                            }));
                        }
                    }
                }
                HostEvent::GuestMessage(ClientMsg::Resign) => {
                    let guest_color = if self.my_color == Color::White {
                        Color::Black
                    } else {
                        Color::White
                    };
                    self.game.resign(guest_color);
                    if let Some(result) = self.game.result() {
                        let _ = host.cmds.send(HostCmd::Send(HostMsg::GameOver {
                            result: result_text(&result).to_string(),
                        }));
                    }
                    self.refresh_status();
                }
                HostEvent::GuestMessage(_) => {}
                HostEvent::Disconnected => {
                    self.connected = false;
                    self.error = Some("Gegner hat die Verbindung getrennt".to_string());
                    if let Some(mut d) = self.discovery.take() {
                        d.shutdown();
                    }
                    self.screen = Screen::MainMenu;
                    keep = false;
                }
            }
        }
        if keep {
            self.host = Some(host);
        } else {
            host.shutdown();
        }
    }

    pub fn poll_client(&mut self) {
        let Some(mut client) = self.client.take() else { return };
        let mut events = Vec::new();
        while let Ok(ev) = client.events.try_recv() {
            events.push(ev);
        }
        let mut keep = true;
        for ev in events {
            match ev {
                ClientEvent::Welcome { host_color, moves } => {
                    self.my_color = if host_color == Color::White {
                        Color::Black
                    } else {
                        Color::White
                    };
                    self.connected = true;
                    if let Some(g) = crate::game::game_from_moves(&moves) {
                        self.game = g;
                        self.move_history = moves;
                    }
                    self.camera = OrbitCamera::new(self.my_color == Color::White);
                    self.refresh_status();
                }
                ClientEvent::MoveApplied(m) => {
                    if let Some(cm) = move_from_dto(&m) {
                        if self.game.make_move(cm) {
                            self.move_history.push(m);
                            self.refresh_status();
                        }
                    }
                }
                ClientEvent::MoveRejected(reason) => {
                    self.error = Some(reason);
                }
                ClientEvent::GameOver(result) => {
                    self.status = result;
                }
                ClientEvent::Sync { fen, moves } => {
                    let _ = fen;
                    if let Some(g) = crate::game::game_from_moves(&moves) {
                        self.game = g;
                        self.move_history = moves;
                        self.refresh_status();
                    }
                }
                ClientEvent::Disconnected(reason) => {
                    self.connected = false;
                    self.error = Some(format!("Verbindung getrennt: {reason}"));
                    self.screen = Screen::MainMenu;
                    keep = false;
                }
            }
        }
        if keep {
            self.client = Some(client);
        } else {
            client.shutdown();
        }
    }

    pub fn poll_net(&mut self) {
        match self.mode {
            Some(Mode::Net { hosting: true }) => self.poll_host(),
            Some(Mode::Net { hosting: false }) => self.poll_client(),
            _ => {}
        }
    }

    pub fn handle_click(&mut self, button: u32) {
        if button == 3 {
            self.orbiting = true;
            return;
        }
        if button != 1 {
            return;
        }
        let (mx, my) = self.last_mouse;
        for b in &self.buttons {
            if crate::ui::hit(b, mx, my) {
                self.on_button(b.id);
                return;
            }
        }
        if self.screen == Screen::Playing && self.my_turn() {
            self.board_click(mx, my);
        }
    }

    pub fn on_button(&mut self, id: usize) {
        match (self.screen, id) {
            (Screen::MainMenu, 1) => self.start_ai_game(self.difficulty),
            (Screen::MainMenu, 2) => {
                self.screen = Screen::HostMenu;
            }
            (Screen::MainMenu, 3) => {
                self.found = crate::net::discovery::discover(
                    "255.255.255.255",
                    crate::net::discovery::DISCOVERY_PORT,
                    700,
                );
                self.screen = Screen::JoinMenu;
            }
            (Screen::MainMenu, 4) => {}
            (Screen::HostMenu, 1) => self.host_color = Color::White,
            (Screen::HostMenu, 2) => self.host_color = Color::Black,
            (Screen::HostMenu, 3) => {
                if let Err(e) = self.start_host(self.host_color) {
                    self.error = Some(e);
                    self.screen = Screen::MainMenu;
                }
            }
            (Screen::HostMenu, 4) => self.screen = Screen::MainMenu,
            (Screen::JoinMenu, 9) => {
                self.found = crate::net::discovery::discover(
                    "255.255.255.255",
                    crate::net::discovery::DISCOVERY_PORT,
                    700,
                );
            }
            (Screen::JoinMenu, 99) => self.screen = Screen::MainMenu,
            (Screen::JoinMenu, id) if id >= 10 && id < 90 => {
                if let Some((announce, addr)) = self.found.get(id - 10).cloned() {
                    let target = format!("{}:{}", addr, announce.port);
                    if let Err(e) = self.start_join(target, &announce.name) {
                        self.error = Some(e);
                    }
                }
            }
            (Screen::Playing, 1) => self.resign(),
            (Screen::Playing, 2) => self.back_to_menu(),
            (Screen::Playing, 3) => match self.mode {
                Some(Mode::Ai { difficulty }) => self.start_ai_game(difficulty),
                Some(Mode::Net { hosting: true }) => {
                    let c = self.my_color;
                    self.back_to_menu();
                    if let Err(e) = self.start_host(c) {
                        self.error = Some(e);
                    }
                }
                Some(Mode::Net { hosting: false }) => {}
                None => {}
            },
            _ => {}
        }
    }

    pub fn handle_cursor_moved(&mut self, x: f32, y: f32) {
        let (lx, ly) = self.last_mouse;
        self.last_mouse = (x, y);
        if self.orbiting {
            self.camera.rotate(x - lx, y - ly);
        }
    }

    pub fn handle_wheel(&mut self, delta: f32) {
        self.camera.zoom(delta);
    }

    pub fn handle_key(&mut self, key: winit::keyboard::Key, text: Option<String>) -> bool {
        match key {
            winit::keyboard::Key::Named(winit::keyboard::NamedKey::Escape) => {
                if self.screen != Screen::MainMenu {
                    self.back_to_menu();
                }
                false
            }
            _ => {
                if let Some(t) = text.as_deref() {
                    match t {
                        "r" if self.screen == Screen::Playing => self.resign(),
                        "d"
                            if self.screen == Screen::MainMenu
                                || self.screen == Screen::HostMenu =>
                        {
                            self.difficulty = (self.difficulty + 1) % 3;
                        }
                        _ => {}
                    }
                }
                false
            }
        }
    }

    pub fn setup_scenario(&mut self, scenario: &str) {
        self.screen = Screen::MainMenu;
        self.error = None;
        match scenario {
            "menu" => {}
            "start" => self.start_ai_game(2),
            "midgame" | "mate" => {
                if let Some(g) = scenario_game(scenario) {
                    self.mode = Some(Mode::Ai { difficulty: 2 });
                    self.game = g;
                    self.my_color = Color::White;
                    self.camera = OrbitCamera::new(true);
                    self.screen = Screen::Playing;
                    self.refresh_status();
                }
            }
            _ => {}
        }
    }
}