use crate::font::FontSystem;
use crate::gl::frame::Frame;
use crate::gl::shader::ShaderManager;
use crate::texture::TextureManager;
use cgmath::{point2, Point2, Vector2};
use glium::winit::dpi::PhysicalSize;
use glium::winit::event::{ElementState, KeyEvent, MouseButton, MouseScrollDelta};
use glium::winit::window::CursorIcon;
use std::time::Duration;

pub trait Screen {
    fn is_visible(&self) -> bool;

    fn set_visible(&mut self, visible: bool);

    fn mouse_move_event(&mut self, pos: Point2<f32>, size: ScreenSize);

    fn click_event(&mut self, button: MouseButton, state: ElementState, size: ScreenSize) -> InputAction;

    fn scroll_event(&mut self, delta: MouseScrollDelta) -> InputAction;

    fn get_cursor(&self, size: ScreenSize) -> Option<CursorIcon>;

    fn keyboard_event(&mut self, event: KeyEvent) -> InputAction;

    fn update(&mut self, dt: Duration, size: ScreenSize);

    fn render(&self, frame: &mut Frame, shaders: &ShaderManager, textures: &TextureManager, font: &mut FontSystem, size: ScreenSize);
}

#[macro_export]
macro_rules! generate_component {
    ($name:ident => $parent: ty, $inner: ty) => {
        pub trait $name: downcast_rs::Downcast {
            fn is_visible(&self) -> bool;

            fn set_visible(&mut self, visible: bool);

            fn bounds(&self) -> Rect;

            fn get_cursor(&self) -> Option<CursorIcon>;

            fn click_event(&mut self, button: MouseButton, state: ElementState, parent: $inner) -> InputAction;

            fn update(&mut self, dt: Duration, parent: $parent, size: ScreenSize);

            fn render(&self, frame: &mut Frame, shaders: &ShaderManager, textures: &TextureManager, font: &FontSystem, proj: Matrix4<f32>, view: Matrix4<f32>);
        }

        downcast_rs::impl_downcast!($name);
    };
}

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
        self.1
    }

    pub fn with_scale(&self, scale: f32) -> Self {
        Self(scale * self.aspect_ratio(), scale)
    }

    pub fn to_ui_scale(&self, pos: impl Into<Point2<f32>>, scale: f32) -> Point2<f32> {
        let mut pos = pos.into();
        pos /= self.height();
        pos *= scale;
        pos.y = scale - pos.y;
        pos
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

#[derive(Copy, Clone)]
pub enum Corner {
    BottomLeft,
    BottomRight,
    TopLeft,
    TopRight,
}

#[derive(Copy, Clone)]
pub struct PositionAnchor(Point2<f32>, Corner);

impl PositionAnchor {
    pub fn new(anchor: impl Into<Point2<f32>>, corner: Corner) -> Self {
        Self(anchor.into(), corner)
    }

    pub fn get_absolute_pos(&self, size: Vector2<f32>, screen_size: ScreenSize) -> Point2<f32> {
        match self.1 {
            Corner::BottomLeft => self.0,
            Corner::BottomRight => point2(screen_size.width() - size.x - self.0.x, self.0.y),
            Corner::TopLeft => point2(self.0.x, screen_size.height() - size.y - self.0.y),
            Corner::TopRight => point2(screen_size.width() - size.x - self.0.x, screen_size.height() - size.y - self.0.y),
        }
    }
}