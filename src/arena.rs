use std::cell::Cell;
use crate::colour::{Colour, ColourHex, ColourU8};
use crate::font::{FontSystem, HorizontalAlignment, VerticalAlignment};
use crate::gl::shader::{ShaderManager, UniformProjView};
use crate::gl::vertex_buffer::{InstanceLine, VertexPos};
use crate::{if_else, make_bitfield, Frame, VertexPosColour};
use ab_glyph::{point, Rect};
use cgmath::{ortho, EuclideanSpace, Matrix4, Point2, Point3, Vector2, Vector3, Zero};
use glium::index::NoIndices;
use glium::index::PrimitiveType::TriangleStrip;
use glium::winit::keyboard::{KeyCode, PhysicalKey};
use glium::{Blend, DrawParameters};
use std::time::Duration;
use bitfield_struct::bitfield;
use glium::winit::event::{ElementState, KeyEvent, MouseButton, MouseScrollDelta};
use crate::screen::{InputAction, Screen, ScreenSize};

pub(super) struct Arena {
    zoom_level: f32,
    vel: Vector2<f32>,
    pos: Point2<f32>,
    frustum: Cell<FrustumHolder>,
    zoom_timer: Duration,
    flags: Flags,
    last_cursor_pos: Point2<f32>,
}

#[bitfield(u8)]
pub(super) struct Flags {
    forward: bool,
    backward: bool,
    leftward: bool,
    rightward: bool,
    middle_mouse_pressed: bool,
    #[bits(3)]
    __: u8
}

make_bitfield!(Flags in Arena => flags);

impl Screen for Arena {
    fn is_visible(&self) -> bool {
        true
    }

    fn set_visible(&mut self, _visible: bool) {

    }

    fn mouse_move_event(&mut self, pos: Point2<f32>, size: ScreenSize) {
        let delta = pos - self.last_cursor_pos;
        self.last_cursor_pos = pos;
        if self.middle_mouse_pressed() {
            let view_range = 16.0 * self.zoom_level;
            let delta_x = delta.x / size.width();
            let delta_y = delta.y / size.height();
            self.pos.x -= delta_x * view_range * size.aspect_ratio();
            self.pos.y += delta_y * view_range;
        }
    }

    fn click_event(&mut self, button: MouseButton, state: ElementState) -> InputAction {
        match button {
            MouseButton::Middle => {
                self.set_middle_mouse_pressed(state.is_pressed());
                InputAction::Consume
            }
            _ => InputAction::Pass,
        }
    }

    fn scroll_event(&mut self, delta: MouseScrollDelta) -> InputAction {
        self.zoom_timer = Duration::from_secs(2);
        let delta = match delta {
            MouseScrollDelta::LineDelta(_, y) => y,
            MouseScrollDelta::PixelDelta(p) => p.y as f32,
        };
        if delta < 0.0 {
            self.zoom_level *= 2.0;
            self.zoom_level = self.zoom_level.min(16.0);
            InputAction::Consume
        } //
        else if delta > 0.0 {
            self.zoom_level /= 2.0;
            self.zoom_level = self.zoom_level.max(1.0 / 16.0);
            InputAction::Consume
        } //
        else {
            InputAction::Pass
        }
    }

    fn keyboard_event(&mut self, event: KeyEvent) -> InputAction {
        match event.physical_key {
            PhysicalKey::Code(KeyCode::KeyW) => {
                self.set_forward(event.state.is_pressed());
                InputAction::Consume
            },
            PhysicalKey::Code(KeyCode::KeyA) => {
                self.set_leftward(event.state.is_pressed());
                InputAction::Consume
            },
            PhysicalKey::Code(KeyCode::KeyS) => {
                self.set_backward(event.state.is_pressed());
                InputAction::Consume
            },
            PhysicalKey::Code(KeyCode::KeyD) => {
                self.set_rightward(event.state.is_pressed());
                InputAction::Consume
            },
            PhysicalKey::Code(KeyCode::F4) => {
                if let FrustumHolder::None = self.frustum.get() {
                    self.frustum.set(FrustumHolder::ShouldCapture);
                } //
                else {
                    self.frustum.set(FrustumHolder::None);
                }
                InputAction::Consume
            }
            _ => InputAction::Pass,
        }
    }

    fn update(&mut self, dt: Duration) {
        self.vel = Vector2::zero();
        self.vel.x += if_else!(self.rightward() => 1.0 ; 0.0);
        self.vel.x += if_else!(self.leftward() => -1.0 ; 0.0);
        self.vel.y += if_else!(self.forward() => 1.0 ; 0.0);
        self.vel.y += if_else!(self.backward() => -1.0 ; 0.0);
        self.vel *= self.zoom_level * 8.0;
        self.pos += self.vel * dt.as_secs_f32();
        self.zoom_timer = self.zoom_timer.saturating_sub(dt);
    }

    fn render(&self, frame: &mut Frame, shaders: &ShaderManager, font: &FontSystem, size: ScreenSize) {
        frame.clear_colour(ColourU8(25, 25, 25, 255));
        self.draw_grid(frame, font, shaders, size);
        self.draw_ui(frame, font, shaders, size.aspect_ratio());
    }
}

#[derive(Copy, Clone)]
struct Frustum(Rect);

#[derive(Copy, Clone)]
enum FrustumHolder {
    None,
    ShouldCapture,
    Captured(Frustum),
}

impl FrustumHolder {
    fn unwrap_or_else(self, f: impl FnOnce() -> Frustum) -> Frustum {
        match self {
            FrustumHolder::None | FrustumHolder::ShouldCapture => f(),
            FrustumHolder::Captured(frustum) => frustum,
        }
    }
}

impl Frustum {
    fn new(x: f32, y: f32, half_dx: f32, half_dy: f32) -> Self {
        Self(Rect {
            min: point(x - half_dx, y - half_dy),
            max: point(x + half_dx, y + half_dy),
        })
    }

    fn get_x0(&self) -> f32 {
        self.0.min.x
    }

    fn get_y0(&self) -> f32 {
        self.0.min.y
    }

    fn get_x1(&self) -> f32 {
        self.0.max.x
    }

    fn get_y1(&self) -> f32 {
        self.0.max.y
    }
}

impl Arena {
    pub(super) fn new() -> Self {
        Self {
            pos: Point2::origin(),
            vel: Vector2::zero(),
            zoom_level: 1.0,
            last_cursor_pos: Point2::origin(),
            flags: Flags::new(),
            frustum: Cell::new(FrustumHolder::None),
            zoom_timer: Duration::from_secs(0),
        }
    }

    fn draw_ui(&self, frame: &mut Frame, font: &FontSystem, shaders: &ShaderManager, aspect_ratio: f32) {
        let display = frame.display();
        let proj_matrix = ortho(
            -aspect_ratio * 50.0,
            aspect_ratio * 50.0,
            -50.0,
            50.0,
            100.0,
            -100.0,
        );
        let view_matrix = Matrix4::look_at_rh(
            Point3::new(0.0, 0.0, 100.0),
            Point3::new(0.0, 0.0, 0.0),
            Vector3::unit_y(),
        );
        //Draw zoom
        if self.zoom_timer > Duration::ZERO {
            let zoom_level_text = format!("x{}", self.zoom_level);
            let alpha = if self.zoom_timer > Duration::from_secs(1) {
                255
            } //
            else {
                (self.zoom_timer.as_secs_f32() * 255.0) as u8
            };
            let (text_width, text_height) = font.width_and_height(&zoom_level_text, 10.0, display);
            let vertex_buffer = {
                let mut buffer = frame.vertex_pos_colour_buffer();
                let mut stack = buffer.stack();
                let alpha = alpha as f32 / 255.0;
                let colour = ColourU8(31, 31, 31, (191.0 * alpha) as u8);
                stack.push_many([
                    VertexPosColour::new(50.0 * aspect_ratio - text_width - 1.5, -50.0 + 0.5, colour),
                    VertexPosColour::new(50.0 * aspect_ratio - 0.5, -50.0 + 0.5, colour),
                    VertexPosColour::new(50.0 * aspect_ratio - text_width - 1.5, -50.0 + text_height - 0.5, colour),
                    VertexPosColour::new(50.0 * aspect_ratio - 0.5, -50.0 + text_height - 0.5, colour),
                ]);
                stack.finish()
            };
            let uniforms = UniformProjView::new(proj_matrix, view_matrix);
            let mut draw_parameters = DrawParameters::default();
            draw_parameters.blend = Blend::alpha_blending();
            frame.draw(shaders.default(), vertex_buffer, NoIndices(TriangleStrip), &uniforms, &draw_parameters);
            font.render_text(frame, &zoom_level_text, HorizontalAlignment::Right(50.0 * aspect_ratio - 1.0), VerticalAlignment::Bottom(-49.0), 10.0, ColourU8(0, 255, 0, alpha), proj_matrix, view_matrix);
        }
        //Draw char creator
        {
            let fill_colour = ColourHex(0xFFAAAFC3);
            let border_colour = ColourHex(0xFF9398AC);
            {
                let mut buffer = frame.vertex_pos_colour_buffer();
                let mut stack = buffer.stack();
                // stack.push_quad(
                //     [
                //         VertexPosColour::new(10.0, 10.0, fill_colour),
                //         VertexPosColour::new(-10.0, 0.0, fill_colour),
                //         VertexPosColour::new(-10.0, -10.0, fill_colour),
                //         VertexPosColour::new(10.0, 0.0, fill_colour),
                //     ],
                // );
            }
            let uniforms = UniformProjView::new(proj_matrix, view_matrix);
            let mut draw_parameters = DrawParameters::default();
            draw_parameters.blend = Blend::alpha_blending();
            // frame.draw(shaders.default(), &self.vertex_buffer_pos_colour, NoIndices(TrianglesList), &uniforms, &draw_parameters);
        }
    }

    fn draw_grid(&self, frame: &mut Frame, font: &FontSystem, shaders: &ShaderManager, size: ScreenSize) {
        let aspect_ratio = size.aspect_ratio();
        let view_range = 8.0 * self.zoom_level;
        let proj_matrix = ortho(
            -aspect_ratio * view_range,
            aspect_ratio * view_range,
            -view_range,
            view_range,
            100.0,
            -100.0,
        );
        let eye = Point3::new(self.pos.x, self.pos.y, 100.0);
        let target = Point3::new(self.pos.x, self.pos.y, 0.0);
        let up = Vector3::unit_y();
        let view_matrix = Matrix4::look_at_rh(eye, target, up);
        let uniforms = UniformProjView::new(proj_matrix, view_matrix);
        let frustum = self.frustum.get().unwrap_or_else(|| Frustum::new(self.pos.x, self.pos.y, view_range * aspect_ratio, view_range));
        if let FrustumHolder::ShouldCapture = self.frustum.get() {
            self.frustum.set(FrustumHolder::Captured(frustum));
        }
        let x0 = frustum.get_x0() as i32 - 1;
        let x1 = frustum.get_x1() as i32 + 1;
        let y0 = frustum.get_y0() as i32 - 1;
        let y1 = frustum.get_y1() as i32 + 1;
        let display = frame.display();
        let vertex_buffer = {
            let mut buffer = frame.vertex_pos_buffer();
            let mut stack = buffer.stack();
            stack.push_many([
                VertexPos::new(0.0, 0.0),
                VertexPos::new(1.0, 0.0),
                VertexPos::new(0.0, 1.0),
                VertexPos::new(1.0, 1.0),
            ]);
            stack.finish()
        };
        const LINE_WIDTH: f32 = 0.05;
        let instance_buffer = {
            let mut buffer = frame.instance_line_buffer();
            let mut stack = buffer.stack();
            for x in x0..=x1 {
                stack.push(InstanceLine::new([LINE_WIDTH, (y1 - y0) as f32], [x as f32 - LINE_WIDTH / 2.0, y0 as f32 - LINE_WIDTH / 2.0], ColourU8::WHITE));
            }
            for y in y0..=y1 {
                stack.push(InstanceLine::new([(x1 - x0) as f32, LINE_WIDTH], [x0 as f32 - LINE_WIDTH / 2.0, y as f32 - LINE_WIDTH / 2.0], ColourU8::WHITE));
            }
            stack.finish()
        };
        frame.draw_indexed(shaders.line(), (vertex_buffer, instance_buffer), NoIndices(TriangleStrip), &uniforms, &DrawParameters::default());
        if self.zoom_level <= 4.0 {
            let mut batch = font.render_in_batch(ColourU8(18, 245, 255, 255), proj_matrix, view_matrix);
            let instance_buffer = {
                let mut buffer = frame.instance_glyph_buffer();
                let mut stack = buffer.stack();
                for x in x0..x1 {
                    for y in y0..y1 {
                        batch.render_text(&format!("{}", x), HorizontalAlignment::Left(x as f32 + 0.05), VerticalAlignment::Bottom(y as f32 + 0.7), 0.75, &mut stack, display);
                    }
                }
                stack.finish()
            };
            batch.end_batch(frame, instance_buffer);
            let mut batch = font.render_in_batch(ColourU8(224, 166, 245, 255), proj_matrix, view_matrix);
            let instance_buffer = {
                let mut buffer = frame.instance_glyph_buffer();
                let mut stack = buffer.stack();
                for x in (x0 + 1)..(x1 + 1) {
                    for y in y0..y1 {
                        batch.render_text(&format!("{}", y), HorizontalAlignment::Right(x as f32 - 0.05), VerticalAlignment::Bottom(y as f32 + 0.1), 0.75, &mut stack, display);
                    }
                }
                stack.finish()
            };
            batch.end_batch(frame, instance_buffer);
        }
    }
}