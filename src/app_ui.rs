use std::collections::HashMap;
use std::num::NonZeroU32;

use chess::Color;
use glutin::config::{Config, ConfigTemplateBuilder, GlConfig};
use glutin::context::{
    ContextApi, ContextAttributesBuilder, NotCurrentGlContext, PossiblyCurrentContext, Version,
};
use glutin::display::{Display, DisplayApiPreference, GlDisplay};
use glutin::surface::{GlSurface, Surface, SurfaceAttributesBuilder, WindowSurface};
use winit::application::ApplicationHandler;
use winit::dpi::PhysicalSize;
use winit::event::{ElementState, MouseScrollDelta, MouseButton, WindowEvent};
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::raw_window_handle::{HasDisplayHandle, HasWindowHandle};
use winit::window::{Window, WindowId};

use crate::app::{App, Screen};
use crate::board::{build_board_mesh, build_highlight_mesh, square_world_center};
use crate::math::{mat_identity, mat_translate};
use crate::mesh::Mesh;
use crate::pieces::{load_piece_library, piece_name, tint_for};
use crate::renderer::{Renderer, SceneItem, TextRun, UiRect};
use crate::ui::{button, Button};

pub const PANEL: [f32; 4] = [0.10, 0.12, 0.18, 0.88];
pub const BTN: [f32; 4] = [0.23, 0.38, 0.55, 0.95];
pub const BTN_ACTIVE: [f32; 4] = [0.30, 0.52, 0.32, 0.95];
pub const TEXT: [f32; 4] = [0.95, 0.95, 0.95, 1.0];
pub const TEXT_DIM: [f32; 4] = [0.70, 0.72, 0.78, 1.0];

pub struct Gl {
    pub guard: PossiblyCurrentContext,
    pub surface: Surface<WindowSurface>,
}

impl Gl {
    pub fn resize(&self, width: u32, height: u32) {
        let w = NonZeroU32::new(width.max(1)).unwrap();
        let h = NonZeroU32::new(height.max(1)).unwrap();
        self.surface.resize(&self.guard, w, h);
    }

    pub fn swap(&self) {
        if let Err(e) = self.surface.swap_buffers(&self.guard) {
            eprintln!("swap_buffers: {e:?}");
        }
    }
}

pub struct SceneAssets {
    pub board: Mesh,
    pub highlight: Mesh,
    pub pieces: HashMap<String, Mesh>,
}

impl SceneAssets {
    pub fn new() -> Result<Self, String> {
        Ok(Self {
            board: build_board_mesh(),
            highlight: build_highlight_mesh(),
            pieces: load_piece_library()?,
        })
    }
}

pub fn create_gl(window: &Window) -> Result<(glow::Context, Gl), String> {
    let dh = window
        .display_handle()
        .map_err(|e| format!("display handle: {e}"))?
        .as_raw();
    let wh = window
        .window_handle()
        .map_err(|e| format!("window handle: {e}"))?
        .as_raw();
    #[cfg(windows)]
    let pref = DisplayApiPreference::Wgl(Some(wh));
    #[cfg(not(windows))]
    let pref = DisplayApiPreference::Egl;
    let display =
        unsafe { Display::new(dh, pref) }.map_err(|e| format!("display: {e:?}"))?;
    let template = ConfigTemplateBuilder::new().with_depth_size(24).build();
    let config = {
        let mut configs = unsafe { display.find_configs(template) }
            .map_err(|e| format!("find_configs: {e:?}"))?;
        let mut picked: Option<Config> = None;
        for c in configs.by_ref() {
            picked = Some(match picked {
                Some(prev) if prev.num_samples() >= c.num_samples() => prev,
                _ => c,
            });
        }
        picked.ok_or("keine passende OpenGL-Konfiguration gefunden")?
    };
    let attrs = ContextAttributesBuilder::new()
        .with_context_api(ContextApi::OpenGl(Some(Version::new(3, 3))))
        .build(Some(wh));
    let context = unsafe { display.create_context(&config, &attrs) }
        .map_err(|e| format!("create_context: {e:?}"))?;
    let size = window.inner_size();
    let surface_attrs = SurfaceAttributesBuilder::<WindowSurface>::new().build(
        wh,
        NonZeroU32::new(size.width.max(1)).unwrap(),
        NonZeroU32::new(size.height.max(1)).unwrap(),
    );
    let surface = unsafe { display.create_window_surface(&config, &surface_attrs) }
        .map_err(|e| format!("create_window_surface: {e:?}"))?;
    let guard = context
        .make_current(&surface)
        .map_err(|e| format!("make_current: {e:?}"))?;
    let display_ref: &'static Display = Box::leak(Box::new(display));
    let ctx = unsafe {
        glow::Context::from_loader_function_cstr(|name| display_ref.get_proc_address(name))
    };
    Ok((
        ctx,
        Gl {
            guard,
            surface,
        },
    ))
}

struct Layout {
    rects: Vec<UiRect>,
    texts: Vec<TextRun>,
    buttons: Vec<Button>,
}

impl Layout {
    fn new() -> Self {
        Self {
            rects: Vec::new(),
            texts: Vec::new(),
            buttons: Vec::new(),
        }
    }

    fn panel(&mut self, x: f32, y: f32, w: f32, h: f32, color: [f32; 4]) {
        self.rects.push(UiRect {
            x,
            y,
            w,
            h,
            color,
        });
    }

    fn text(&mut self, s: &str, x: f32, y: f32, scale: f32, color: [f32; 4]) {
        self.texts.push(TextRun {
            text: s.to_string(),
            x,
            y,
            scale,
            color,
        });
    }

    fn button(&mut self, id: usize, x: f32, y: f32, w: f32, h: f32, label: &str, active: bool) {
        self.panel(x, y, w, h, if active { BTN_ACTIVE } else { BTN });
        let tw = label.chars().count() as f32 * 16.0;
        self.text(label, x + (w - tw) * 0.5, y + (h - 16.0) * 0.5, 2.0, TEXT);
        self.buttons.push(button(id, x, y, w, h, label));
    }
}

fn build_ui(app: &mut App, l: &mut Layout) {
    match app.screen {
        Screen::MainMenu => {
            l.panel(40.0, 120.0, 340.0, 420.0, PANEL);
            l.text("3D SCHACH", 100.0, 150.0, 3.0, TEXT);
            l.button(1, 70.0, 220.0, 280.0, 44.0, "Gegen Computer", false);
            l.text(
                &format!("Staerke: {}  (D wechselt)", app.difficulty + 1),
                110.0,
                272.0,
                1.5,
                TEXT_DIM,
            );
            l.button(2, 70.0, 310.0, 280.0, 44.0, "Spiel erstellen", false);
            l.button(3, 70.0, 380.0, 280.0, 44.0, "Spiel beitreten", false);
            l.text("ESC = Menue, R = Aufgeben", 70.0, 470.0, 1.5, TEXT_DIM);
            l.text("Rechtsklick ziehen = Kamera", 70.0, 495.0, 1.5, TEXT_DIM);
        }
        Screen::HostMenu => {
            l.panel(40.0, 120.0, 340.0, 400.0, PANEL);
            l.text("SPIEL ERSTELLEN", 75.0, 150.0, 2.5, TEXT);
            l.button(
                1,
                70.0,
                220.0,
                130.0,
                44.0,
                "Weiss",
                app.host_color == Color::White,
            );
            l.button(
                2,
                210.0,
                220.0,
                130.0,
                44.0,
                "Schwarz",
                app.host_color == Color::Black,
            );
            l.text("Der Host waehlt seine Farbe", 80.0, 280.0, 1.5, TEXT_DIM);
            l.button(3, 70.0, 330.0, 270.0, 44.0, "Start", false);
            l.button(4, 70.0, 400.0, 270.0, 44.0, "Zurueck", false);
        }
        Screen::JoinMenu => {
            l.panel(40.0, 100.0, 460.0, 520.0, PANEL);
            l.text("SPIEL BEITRETEN", 90.0, 125.0, 2.5, TEXT);
            let mut y = 180.0f32;
            if app.found.is_empty() {
                l.text("Kein Spiel gefunden.", 70.0, y, 1.5, TEXT_DIM);
                y += 30.0;
            }
            for (i, (a, addr)) in app.found.iter().enumerate() {
                if i >= 8 {
                    break;
                }
                l.button(
                    10 + i,
                    70.0,
                    y,
                    400.0,
                    40.0,
                    &format!("{}  @ {}:{}", a.name, addr, a.port),
                    false,
                );
                y += 50.0;
            }
            l.button(9, 70.0, y + 10.0, 400.0, 40.0, "Neu suchen", false);
            l.button(99, 70.0, y + 60.0, 400.0, 40.0, "Zurueck", false);
        }
        Screen::Playing => {
            l.panel(20.0, 16.0, 560.0, 92.0, PANEL);
            l.text(&app.status, 36.0, 30.0, 2.0, TEXT);
            if let Some(err) = &app.error {
                l.text(
                    &format!("Fehler: {err}"),
                    36.0,
                    60.0,
                    1.5,
                    [1.0, 0.6, 0.5, 1.0],
                );
            } else if !app.my_turn() && app.game_over().is_none() && app.connected {
                l.text("Gegner ist am Zug...", 36.0, 60.0, 1.5, TEXT_DIM);
            }
            if app.game_over().is_some() {
                l.panel(
                    app.width * 0.5 - 240.0,
                    app.height * 0.5 - 110.0,
                    480.0,
                    220.0,
                    PANEL,
                );
                let result = app.status.clone();
                l.text(
                    &result,
                    app.width * 0.5 - 200.0,
                    app.height * 0.5 - 70.0,
                    2.0,
                    TEXT,
                );
                l.button(
                    3,
                    app.width * 0.5 - 210.0,
                    app.height * 0.5 + 10.0,
                    200.0,
                    44.0,
                    "Nochmal",
                    false,
                );
                l.button(
                    2,
                    app.width * 0.5 + 10.0,
                    app.height * 0.5 + 10.0,
                    200.0,
                    44.0,
                    "Menue",
                    false,
                );
            } else {
                l.button(
                    1,
                    app.width - 190.0,
                    20.0,
                    170.0,
                    40.0,
                    "Aufgeben [R]",
                    false,
                );
                l.button(2, 20.0, app.height - 60.0, 150.0, 40.0, "Menue [ESC]", false);
            }
        }
    }
}

pub fn render(app: &mut App, renderer: &mut Renderer, assets: &SceneAssets, w: f32, h: f32) {
    app.width = w;
    app.height = h;
    renderer.begin_frame(w, h);

    let view = app.camera.view_matrix();
    let proj = app.camera.projection(w / h.max(1.0));
    let mut items: Vec<SceneItem> = Vec::new();
    items.push(SceneItem {
        mesh: &assets.board,
        model: mat_identity(),
        tint: [1.0, 1.0, 1.0],
        alpha: 1.0,
        use_vertex_color: true,
    });
    if app.screen == Screen::Playing {
        if let Some(sel) = app.selected {
            let (x, z) = square_world_center(sel);
            items.push(SceneItem {
                mesh: &assets.highlight,
                model: mat_translate(x, 0.01, z),
                tint: [1.0, 0.85, 0.25],
                alpha: 0.45,
                use_vertex_color: false,
            });
        }
        for m in &app.selected_moves {
            let (x, z) = square_world_center(m.get_dest());
            items.push(SceneItem {
                mesh: &assets.highlight,
                model: mat_translate(x, 0.01, z),
                tint: [0.35, 0.85, 0.45],
                alpha: 0.40,
                use_vertex_color: false,
            });
        }
        let board = app.board();
        for idx in 0..64usize {
            let sq = chess::Square::make_square(
                chess::Rank::from_index(idx / 8),
                chess::File::from_index(idx % 8),
            );
            let Some(piece) = board.piece_on(sq) else {
                continue;
            };
            let Some(color) = board.color_on(sq) else {
                continue;
            };
            let (x, z) = square_world_center(sq);
            if let Some(mesh) = assets.pieces.get(piece_name(piece)) {
                items.push(SceneItem {
                    mesh,
                    model: mat_translate(x, 0.0, z),
                    tint: tint_for(color),
                    alpha: 1.0,
                    use_vertex_color: false,
                });
            }
        }
    }
    renderer.draw_scene(&view, &proj, &items);

    let mut l = Layout::new();
    build_ui(app, &mut l);
    renderer.draw_ui(w, h, &l.rects);
    renderer.draw_text(w, h, &l.texts);
    app.buttons = l.buttons;
}

pub struct Runner {
    pub app: App,
    pub assets: SceneAssets,
    pub renderer: Option<Renderer>,
    pub gl: Option<Gl>,
    pub window: Option<Window>,
    pub screenshot: Option<(String, String)>,
}

impl ApplicationHandler for Runner {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        let is_screenshot = self.screenshot.is_some();
        let mut attrs = Window::default_attributes()
            .with_title("3D Schach")
            .with_inner_size(PhysicalSize::new(1280u32, 720u32));
        if is_screenshot {
            attrs = attrs.with_decorations(false).with_visible(false);
        }
        let window = match event_loop.create_window(attrs) {
            Ok(w) => w,
            Err(e) => {
                eprintln!("Fenster fehlgeschlagen: {e}");
                event_loop.exit();
                return;
            }
        };
        let (ctx, gl) = match create_gl(&window) {
            Ok(v) => v,
            Err(e) => {
                eprintln!("OpenGL fehlgeschlagen: {e}");
                event_loop.exit();
                return;
            }
        };
        let renderer = match Renderer::new(ctx) {
            Ok(r) => r,
            Err(e) => {
                eprintln!("Renderer fehlgeschlagen: {e}");
                event_loop.exit();
                return;
            }
        };
        self.window = Some(window);
        self.renderer = Some(renderer);
        self.gl = Some(gl);
        if let Some((scenario, path)) = self.screenshot.take() {
            self.app.setup_scenario(&scenario);
            self.app.width = 1280.0;
            self.app.height = 720.0;
            if let Some(renderer) = &mut self.renderer {
                render(&mut self.app, renderer, &self.assets, 1280.0, 720.0);
                let pixels = renderer.read_pixels(1280, 720);
                let mut flipped = vec![0u8; pixels.len()];
                for row in 0..720u32 {
                    let src = ((720 - 1 - row) * 1280 * 4) as usize;
                    let dst = (row * 1280 * 4) as usize;
                    flipped[dst..dst + (1280 * 4) as usize]
                        .copy_from_slice(&pixels[src..src + (1280 * 4) as usize]);
                }
                match image::save_buffer(&path, &flipped, 1280, 720, image::ColorType::Rgba8) {
                    Ok(()) => println!("Screenshot gespeichert: {path}"),
                    Err(e) => eprintln!("PNG fehlgeschlagen: {e}"),
                }
            }
            event_loop.exit();
            return;
        }
        if let Some(w) = &self.window {
            w.request_redraw();
        }
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        _window_id: WindowId,
        event: WindowEvent,
    ) {
        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::RedrawRequested => {
                if let (Some(gl), Some(renderer)) = (&self.gl, &mut self.renderer) {
                    let size = self
                        .window
                        .as_ref()
                        .map(|w| w.inner_size())
                        .unwrap_or(PhysicalSize::new(1280, 720));
                    let (w, h) = (size.width.max(1) as f32, size.height.max(1) as f32);
                    render(&mut self.app, renderer, &self.assets, w, h);
                    gl.swap();
                }
            }
            WindowEvent::Resized(size) => {
                if let Some(gl) = &self.gl {
                    gl.resize(size.width, size.height);
                }
            }
            WindowEvent::KeyboardInput { event, .. } => {
                if event.state == ElementState::Pressed {
                    let text = event.text.as_ref().map(|t| t.to_string());
                    if self.app.handle_key(event.logical_key, text) {
                        event_loop.exit();
                    }
                }
            }
            WindowEvent::CursorMoved { position, .. } => {
                self.app
                    .handle_cursor_moved(position.x as f32, position.y as f32);
            }
            WindowEvent::MouseInput { state, button, .. } => {
                let code = match button {
                    MouseButton::Left => 1,
                    MouseButton::Middle => 2,
                    MouseButton::Right => 3,
                    _ => 0,
                };
                if state == ElementState::Pressed {
                    self.app.handle_click(code);
                } else if button == MouseButton::Right {
                    self.app.orbiting = false;
                }
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let d = match delta {
                    MouseScrollDelta::LineDelta(_, y) => y * 60.0,
                    MouseScrollDelta::PixelDelta(p) => p.y as f32,
                };
                self.app.handle_wheel(d);
            }
            _ => {}
        }
    }

    fn about_to_wait(&mut self, _event_loop: &ActiveEventLoop) {
        self.app.poll_net();
        if let Some(w) = &self.window {
            w.request_redraw();
        }
    }
}

pub fn run(app: App, screenshot: Option<(String, String)>) -> Result<(), String> {
    let event_loop = EventLoop::new().map_err(|e| format!("event loop: {e}"))?;
    let mut runner = Runner {
        app,
        assets: SceneAssets::new()?,
        renderer: None,
        gl: None,
        window: None,
        screenshot,
    };
    event_loop
        .run_app(&mut runner)
        .map_err(|e| format!("run_app: {e}"))?;
    Ok(())
}