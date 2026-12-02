use std::time::Duration;
use cgmath::Point2;
use glium::winit::dpi::PhysicalSize;
use glium::winit::event::{ElementState, KeyEvent, MouseButton, MouseScrollDelta};
use crate::font::FontSystem;
use crate::gl::frame::Frame;
use crate::gl::shader::ShaderManager;

pub trait Screen {
    fn is_visible(&self) -> bool;

    fn set_visible(&mut self, visible: bool);

    fn mouse_move_event(&mut self, pos: Point2<f32>, size: ScreenSize);

    fn click_event(&mut self, button: MouseButton, state: ElementState) -> InputAction;

    fn scroll_event(&mut self, delta: MouseScrollDelta) -> InputAction;

    fn keyboard_event(&mut self, event: KeyEvent) -> InputAction;

    fn update(&mut self, dt: Duration);

    fn render(&self, frame: &mut Frame, shaders: &ShaderManager, font: &FontSystem, size: ScreenSize);
}

#[derive(Copy, Clone)]
pub struct ScreenSize(f32, f32);

impl ScreenSize {
    pub fn aspect_ratio(&self) -> f32 {
        self.0 / self.1
    }

    pub fn width(&self) -> f32 {
        self.0
    }

    pub fn height(&self) -> f32 {
        self.0
    }
}

impl From<PhysicalSize<u32>> for ScreenSize {
    fn from(size: PhysicalSize<u32>) -> Self {
        Self(size.width as f32, size.height as f32)
    }
}

#[derive(Copy, Clone)]
pub enum InputAction {
    Consume,
    Pass,
}