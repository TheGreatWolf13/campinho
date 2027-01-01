#![windows_subsystem = "windows"]

mod arena;
mod atlas;
pub mod colour;
pub mod font;
pub mod gl;
pub mod screen;
pub mod texture;
pub mod util;

use crate::arena::Arena;
use crate::colour::ColourManager;
use crate::font::FontSystem;
use crate::gl::frame::{Frame, FrameEngine};
use crate::gl::shader::ShaderManager;
use crate::gl::vertex_buffer::VertexPosColour;
use crate::screen::Screen;
use crate::texture::TextureManager;
use crate::util::{OptionExt, ResultExt};
use cgmath::Point2;
use glium::backend::glutin::SimpleWindowBuilder;
use glium::glutin::config::ConfigTemplateBuilder;
use glium::glutin::surface::WindowSurface;
use glium::winit::application::ApplicationHandler;
use glium::winit::event::WindowEvent;
use glium::winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use glium::winit::window::{CursorIcon, Icon, Window, WindowAttributes, WindowId};
use glium::Display;
use log::{debug, info};
use oxideav_ico::{decode_all, select_best_fit};
use rust_embed::Embed;
use std::time::{Duration, Instant};
use try_block::try_block;

struct Campinho {
    window: Window,
    arena: Arena,
    shader_manager: ShaderManager,
    fps: usize,
    last_fps_time: Instant,
    last_frame_time: Instant,
    accumulated_frame_time: Duration,
    font_system: FontSystem,
    draw_calls: u32,
    frame_engine: FrameEngine,
    texture_manager: &'static TextureManager,
    colour_wheel_manager: ColourManager,
}

impl ApplicationHandler for Campinho {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        event_loop.set_control_flow(ControlFlow::Poll)
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _window_id: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => {
                info!("Close requested");
                event_loop.exit();
            }
            WindowEvent::Resized(_) => {
                self.window.request_redraw();
            }
            WindowEvent::RedrawRequested => {
                self.window.request_redraw();
                let current_time = Instant::now();
                self.arena.update(current_time - self.last_frame_time, self.window.inner_size().into());
                self.window.set_cursor(self.arena.get_cursor(self.window.inner_size().into()).unwrap_or(CursorIcon::Default));
                self.last_frame_time = current_time;
                self.render();
                self.accumulated_frame_time += Instant::now() - current_time;
            }
            WindowEvent::MouseWheel { delta, .. } => {
                self.arena.scroll_event(delta);
            }
            WindowEvent::KeyboardInput { event, .. } => {
                self.arena.keyboard_event(event);
            }
            WindowEvent::CursorMoved { position: pos, .. } => {
                self.arena.mouse_move_event(Point2::new(pos.x as f32, pos.y as f32), self.window.inner_size().into());
            }
            WindowEvent::MouseInput { state, button, .. } => {
                self.arena.click_event(button, state, self.window.inner_size().into());
            }
            _ => (),
        }
    }
}

impl Campinho {
    fn new(window: Window, display: Display<WindowSurface>) -> Self {
        Self {
            shader_manager: ShaderManager::new(&display),
            arena: Arena::new(),
            font_system: FontSystem::new(&display),
            window,
            fps: 0,
            last_fps_time: Instant::now(),
            last_frame_time: Instant::now(),
            accumulated_frame_time: Duration::ZERO,
            draw_calls: 0,
            colour_wheel_manager: ColourManager::new(&display),
            texture_manager: Box::leak(Box::new(TextureManager::new(&display))),
            frame_engine: FrameEngine::new(display),
        }
    }

    fn render(&mut self) {
        let current_time = Instant::now();
        if (current_time - self.last_fps_time).as_secs_f32() > 1.0 {
            self.last_fps_time = current_time;
            debug!("FPS: {} / Average Frame Time: {:1.2} ms / Average draw calls per frame: {}", self.fps, self.accumulated_frame_time.as_secs_f64() * 1_000.0 / self.fps as f64, self.draw_calls as f64 / self.fps as f64);
            self.fps = 0;
            self.accumulated_frame_time = Duration::ZERO;
            self.draw_calls = 0;
        }
        let mut frame = self.frame_engine.start_frame();
        self.arena.render(&mut frame, &self.shader_manager, self.texture_manager, &mut self.font_system, self.window.inner_size().into());
        self.draw_calls += frame.draw_calls();
        self.fps += 1;
    }
}

fn main() {
    hide_console_window();
    unsafe {
        //SAFETY: called from a single threaded environment
        std::env::set_var("RUST_LOG", "debug");
    }
    env_logger::builder().format_source_path(true).format_target(false).init();
    let event_loop = EventLoop::builder().build().expect("Failed to create event loop");
    let (window, display) = SimpleWindowBuilder::new()
        .set_window_builder(WindowAttributes::default()
            .with_window_icon(try_block! {
                let icons = decode_all(include_bytes!("../res/icon_hd.ico")).throw_ok("Couldn't load icon")?.into_iter().map(|f| f.image).collect::<Vec<_>>();
                let index = select_best_fit(&icons, 24).throw("Couldn't load icon: empty image")?;
                let icon = icons.into_iter().nth(index)?;
                let width = icon.width();
                let height = icon.height();
                Icon::from_rgba(icon.into_raw(), width, height).ok()
            })
        )
        .with_title("Campinho Eletrônico V0.1.0")
        .with_config_template_builder(ConfigTemplateBuilder::new().with_multisampling(4).prefer_hardware_accelerated(Some(true)))
        .build(&event_loop);
    let mut campinho = Campinho::new(window, display);
    event_loop.run_app(&mut campinho).unwrap();
}

fn hide_console_window() {
    unsafe {
        winapi::um::wincon::FreeConsole();
        winapi::um::wincon::AttachConsole(winapi::um::wincon::ATTACH_PARENT_PROCESS);
    };
}

#[derive(Embed)]
#[folder = "res"]
pub struct Assets;