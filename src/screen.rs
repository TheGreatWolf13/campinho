use crate::font::FontSystem;
use crate::gl::frame::Frame;
use crate::gl::shader::ShaderManager;
use crate::texture::TextureManager;
use crate::util::Rect;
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

    fn render(&self, frame: &mut Frame, shaders: &ShaderManager, textures: &'static TextureManager, font: &mut FontSystem, size: ScreenSize);
}

#[macro_export]
macro_rules! generate_component {
    ($name:ident => $parent: ty, $inner: ty) => {
        pub trait $name: downcast_rs::Downcast {
            fn is_visible(&self) -> bool;

            fn set_visible(&mut self, visible: bool);

            fn bounds(&self) -> Rect;

            fn get_cursor(&self, cursor_pos: Point2<f32>) -> Option<CursorIcon>;

            fn click_event(&mut self, button: MouseButton, state: ElementState, cursor_pos: Point2<f32>, parent: $inner) -> InputAction;

            fn update(&mut self, dt: Duration, parent: $parent, size: ScreenSize);

            fn render(&self, batch_manager: &mut crate::gl::batch::BatchManager, textures: &'static TextureManager, font: &FontSystem, proj: cgmath::Matrix4<f32>, view: cgmath::Matrix4<f32>);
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

    pub fn with_scale(&self, scale: f32) -> Vector2<f32> {
        (scale * self.aspect_ratio(), scale).into()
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
pub enum Alignment {
    BottomLeft,
    BottomCentre,
    BottomRight,
    MiddleLeft,
    MiddleCentre,
    MiddleRight,
    TopLeft,
    TopCentre,
    TopRight,
}

#[derive(Copy, Clone)]
pub struct PositionAnchor(Point2<f32>, Alignment);

impl PositionAnchor {
    pub fn new(anchor: impl Into<Point2<f32>>, corner: Alignment) -> Self {
        Self(anchor.into(), corner)
    }

    pub fn get_absolute_pos(&self, size: Vector2<f32>, container_bounds: Rect) -> Point2<f32> {
        let x = match self.1 {
            Alignment::BottomLeft | Alignment::MiddleLeft | Alignment::TopLeft => container_bounds.min().x + self.0.x,
            Alignment::BottomCentre | Alignment::MiddleCentre | Alignment::TopCentre => container_bounds.min().x + container_bounds.width() / 2.0 - size.x / 2.0 + self.0.x,
            Alignment::BottomRight | Alignment::MiddleRight | Alignment::TopRight => container_bounds.max().x - size.x - self.0.x,
        };
        let y = match self.1 {
            Alignment::BottomLeft | Alignment::BottomCentre | Alignment::BottomRight => container_bounds.min().y + self.0.y,
            Alignment::MiddleLeft | Alignment::MiddleCentre | Alignment::MiddleRight => container_bounds.min().y + container_bounds.height() / 2.0 - size.y / 2.0 + self.0.y,
            Alignment::TopLeft | Alignment::TopCentre | Alignment::TopRight => container_bounds.max().y - size.y - self.0.y,
        };
        point2(x, y)
    }
}