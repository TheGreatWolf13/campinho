use crate::colour::{Colour, ColourHex, ColourU8};
use crate::font::{FontSystem, HorizontalAlignment, VerticalAlignment};
use crate::gl::shader::{ShaderManager, UniformProjView};
use crate::gl::vertex_buffer::{InstanceLine, VertexPos};
use crate::{if_else, Frame, VertexPosColour};
use ab_glyph::{point, Rect};
use cgmath::{ortho, Matrix4, Point3, Vector2, Vector3};
use glium::index::NoIndices;
use glium::index::PrimitiveType::{TriangleStrip, TrianglesList};
use glium::winit::dpi::PhysicalSize;
use glium::winit::keyboard::KeyCode;
use glium::{Blend, DrawParameters};
use std::time::Duration;

pub(super) struct Arena {
    zoom_level: f32,
    vx: f32,
    vy: f32,
    x: f32,
    y: f32,
    forward: bool,
    backward: bool,
    leftward: bool,
    rightward: bool,
    frustum: FrustumHolder,
    zoom_timer: Duration,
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
            x: 0.0,
            y: 0.0,
            vx: 0.0,
            vy: 0.0,
            zoom_level: 1.0,
            forward: false,
            backward: false,
            leftward: false,
            rightward: false,
            frustum: FrustumHolder::None,
            zoom_timer: Duration::from_secs(0),
        }
    }

    pub(super) fn toggle_capture_frustum(&mut self) {
        if let FrustumHolder::None = self.frustum {
            self.frustum = FrustumHolder::ShouldCapture;
        } //
        else {
            self.frustum = FrustumHolder::None;
        }
    }

    pub(super) fn mouse_moved(&mut self, delta: Vector2<f32>, middle_pressed: bool, size: PhysicalSize<u32>) {
        if middle_pressed {
            let view_range = 16.0 * self.zoom_level;
            let aspect_ratio = size.width as f32 / size.height as f32;
            let delta_x = delta.x / size.width as f32;
            let delta_y = delta.y / size.height as f32;
            self.x -= delta_x * view_range * aspect_ratio;
            self.y += delta_y * view_range;
        }
    }

    pub(super) fn handle_keys(&mut self, key: KeyCode, pressed: bool) {
        match key {
            KeyCode::KeyW => self.forward = pressed,
            KeyCode::KeyA => self.leftward = pressed,
            KeyCode::KeyS => self.backward = pressed,
            KeyCode::KeyD => self.rightward = pressed,
            _ => (),
        }
    }

    pub(super) fn zoom(&mut self, delta: f32) {
        self.zoom_timer = Duration::from_secs(2);
        if delta < 0.0 {
            self.zoom_level *= 2.0;
            self.zoom_level = self.zoom_level.min(16.0);
        } //
        else if delta > 0.0 {
            self.zoom_level /= 2.0;
            self.zoom_level = self.zoom_level.max(1.0 / 16.0);
        }
    }

    pub(super) fn update(&mut self, dt: Duration) {
        self.vx = 0.0;
        self.vy = 0.0;
        self.vx += if_else!(self.rightward => 1.0 ; 0.0);
        self.vx += if_else!(self.leftward => -1.0 ; 0.0);
        self.vy += if_else!(self.forward => 1.0 ; 0.0);
        self.vy += if_else!(self.backward => -1.0 ; 0.0);
        self.vx *= self.zoom_level * 8.0;
        self.vy *= self.zoom_level * 8.0;
        self.x += self.vx * dt.as_secs_f32();
        self.y += self.vy * dt.as_secs_f32();
        self.zoom_timer = self.zoom_timer.saturating_sub(dt);
    }

    pub(super) fn render(&mut self, frame: &mut Frame, shaders: &ShaderManager, font: &mut FontSystem, size: PhysicalSize<u32>) {
        let aspect_ratio = size.width as f32 / size.height as f32;
        frame.clear_colour(ColourU8(25, 25, 25, 255));
        self.draw_grid(frame, font, shaders, size);
        self.draw_ui(frame, font, shaders, aspect_ratio);
    }

    fn draw_ui(&mut self, frame: &mut Frame, font: &mut FontSystem, shaders: &ShaderManager, aspect_ratio: f32) {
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
                stack.push_quad([
                    VertexPosColour::new(50.0 * aspect_ratio - 0.5, -50.0 + text_height - 0.5, colour),
                    VertexPosColour::new(50.0 * aspect_ratio - 0.5, -50.0 + 0.5, colour),
                    VertexPosColour::new(50.0 * aspect_ratio - text_width - 1.5, -50.0 + 0.5, colour),
                    VertexPosColour::new(50.0 * aspect_ratio - text_width - 1.5, -50.0 + text_height - 0.5, colour),
                ]);
                drop(stack);
                buffer.finish()
            };
            let uniforms = UniformProjView::new(proj_matrix, view_matrix);
            let mut draw_parameters = DrawParameters::default();
            draw_parameters.blend = Blend::alpha_blending();
            frame.draw(shaders.default(), vertex_buffer, NoIndices(TrianglesList), &uniforms, &draw_parameters);
            font.render_text(frame, &zoom_level_text, HorizontalAlignment::Right(50.0 * aspect_ratio - 1.0), VerticalAlignment::Bottom(-49.0), 10.0, ColourU8(0, 255, 0, alpha), proj_matrix, view_matrix);
        }
        //Draw char creator
        {
            let fill_colour = ColourHex(0xFFAAAFC3);
            let border_colour = ColourHex(0xFF9398AC);
            {
                let mut buffer = frame.vertex_pos_colour_buffer();
                let mut stack = buffer.stack();
                stack.push_quad(
                    [
                        VertexPosColour::new(10.0, 10.0, fill_colour),
                        VertexPosColour::new(-10.0, 0.0, fill_colour),
                        VertexPosColour::new(-10.0, -10.0, fill_colour),
                        VertexPosColour::new(10.0, 0.0, fill_colour),
                    ],
                );
            }
            let uniforms = UniformProjView::new(proj_matrix, view_matrix);
            let mut draw_parameters = DrawParameters::default();
            draw_parameters.blend = Blend::alpha_blending();
            // frame.draw(shaders.default(), &self.vertex_buffer_pos_colour, NoIndices(TrianglesList), &uniforms, &draw_parameters);
        }
    }

    fn draw_grid(&mut self, frame: &mut Frame, font: &mut FontSystem, shaders: &ShaderManager, size: PhysicalSize<u32>) {
        let aspect_ratio = size.width as f32 / size.height as f32;
        let view_range = 8.0 * self.zoom_level;
        let proj_matrix = ortho(
            -aspect_ratio * view_range,
            aspect_ratio * view_range,
            -view_range,
            view_range,
            100.0,
            -100.0,
        );
        let eye = Point3::new(self.x, self.y, 100.0);
        let target = Point3::new(self.x, self.y, 0.0);
        let up = Vector3::unit_y();
        let view_matrix = Matrix4::look_at_rh(eye, target, up);
        let uniforms = UniformProjView::new(proj_matrix, view_matrix);
        let frustum = self.frustum.unwrap_or_else(|| Frustum::new(self.x, self.y, view_range * aspect_ratio, view_range));
        if let FrustumHolder::ShouldCapture = self.frustum {
            self.frustum = FrustumHolder::Captured(frustum);
        }
        let x0 = frustum.get_x0() as i32 - 1;
        let x1 = frustum.get_x1() as i32 + 1;
        let y0 = frustum.get_y0() as i32 - 1;
        let y1 = frustum.get_y1() as i32 + 1;
        let display = frame.display();
        let vertex_buffer = {
            let mut buffer = frame.vertex_pos_buffer();
            let mut stack = buffer.stack();
            stack.push_quad([
                VertexPos::new(1.0, 0.0),
                VertexPos::new(0.0, 0.0),
                VertexPos::new(0.0, 1.0),
                VertexPos::new(1.0, 1.0),
            ]);
            drop(stack);
            buffer.finish()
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
            drop(stack);
            buffer.finish()
        };
        frame.draw_indexed(shaders.line(), (vertex_buffer, instance_buffer), NoIndices(TriangleStrip), &uniforms, &DrawParameters::default());
        if self.zoom_level < 4.0 {
            let mut batch = font.render_in_batch(ColourU8(18, 245, 255, 255), proj_matrix, view_matrix);
            let instance_buffer = {
                let mut buffer = frame.instance_glyph_buffer();
                let mut stack = buffer.stack();
                for x in x0..x1 {
                    for y in y0..y1 {
                        batch.render_text(&format!("{}", x), HorizontalAlignment::Left(x as f32 + 0.05), VerticalAlignment::Bottom(y as f32 + 0.7), 0.75, &mut stack, display);
                    }
                }
                drop(stack);
                buffer.finish()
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
                drop(stack);
                buffer.finish()
            };
            batch.end_batch(frame, instance_buffer);
        }
    }
}