use crate::font::FontSystem;
use crate::gl::frame::Frame;
use crate::gl::shader::ShaderManager;
use crate::util::Rect;
use cgmath::{Matrix4, Point2};
use downcast_rs::{impl_downcast, Downcast};
use glium::winit::dpi::PhysicalSize;
use glium::winit::event::{ElementState, KeyEvent, MouseButton, MouseScrollDelta};
use std::time::Duration;

pub trait Screen {
    fn is_visible(&self) -> bool;

    fn set_visible(&mut self, visible: bool);

    fn mouse_move_event(&mut self, pos: Point2<f32>, size: ScreenSize);

    fn click_event(&mut self, button: MouseButton, state: ElementState) -> InputAction;

    fn scroll_event(&mut self, delta: MouseScrollDelta) -> InputAction;

    fn keyboard_event(&mut self, event: KeyEvent) -> InputAction;

    fn update(&mut self, dt: Duration, size: ScreenSize);

    fn render(&self, frame: &mut Frame, shaders: &ShaderManager, font: &FontSystem, size: ScreenSize);
}

pub trait Component: Downcast {
    type Parent: Screen;

    fn is_visible(&self) -> bool;

    fn set_visible(&mut self, visible: bool);

    fn bounds(&self) -> Rect;

    fn update(&mut self, dt: Duration, parent: &Self::Parent, size: ScreenSize);

    fn render(&self, frame: &mut Frame, shaders: &ShaderManager, font: &FontSystem, size: ScreenSize, proj: Matrix4<f32>, view: Matrix4<f32>);
}

impl_downcast!(Component assoc Parent);

#[derive(Copy, Clone)]
pub struct ScreenSize(f32, f32);

impl ScreenSize {
    pub const fn aspect_ratio(&self) -> f32 {
        self.0 / self.1
    }

    pub const fn width(&self) -> f32 {
        self.0
    }

    pub const fn height(&self) -> f32 {
        self.0
    }

    pub fn scale(&self, cursor_pos: Point2<f32>, scale: f32) -> Point2<f32> {
        let mut cursor_pos = cursor_pos;
        cursor_pos.x /= self.width() * scale;
        cursor_pos.y /= self.height() * scale;
        cursor_pos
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