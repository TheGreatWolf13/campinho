use crate::arena::char_side_panel::CharSidePanel;
use crate::colour::{Colour::Trait, ColourHex, ColourU8};
use crate::font::{FontSystem, HorizontalAlignment, VerticalAlignment};
use crate::gl::shader::{ShaderManager, UniformProjView, UniformProjViewSampler};
use crate::gl::vertex_buffer::{InstanceQuadColour, InstanceQuadUv, LineLength};
use crate::screen::{Alignment, InputAction, PositionAnchor, Screen, ScreenSize};
use crate::texture::{TextureHandle, TextureManager};
use crate::util::{Lerp, Rect};
use crate::{generate_component, if_else, impl_deref, Frame, VertexPosColour};
use bitfield_struct::bitfield;
use borrow::partial as p;
use borrow::{HasUsageTrackedFields, PartialHelper};
use cgmath::{ortho, EuclideanSpace, Matrix4, Point2, Point3, Vector2, Vector3, Zero};
use glium::index::NoIndices;
use glium::index::PrimitiveType::TriangleStrip;
use glium::winit::event::{ElementState, KeyEvent, MouseButton, MouseScrollDelta};
use glium::winit::keyboard::{KeyCode, PhysicalKey};
use glium::winit::window::CursorIcon;
use glium::{Blend, DrawParameters};
use itertools::Itertools;
use log::{error, info};
use std::cell::{Cell, RefCell};
use std::mem::MaybeUninit;
use std::time::Duration;
use strum::{EnumCount, IntoEnumIterator};
use strum_macros::{EnumCount, EnumIter};

const SCREEN_SCALE: f32 = 100.0;

#[derive(borrow::Partial)]
#[module(crate::arena)]
pub(super) struct Arena {
    zoom_level: f32,
    vel: Vector2<f32>,
    pos: Point2<f32>,
    frustum: Cell<FrustumHolder>,
    zoom_timer: Duration,
    flags: Flags,
    last_cursor_pos: Point2<f32>,
    components: [Box<RefCell<dyn Component>>; Components::COUNT],
}

#[bitfield(u8)]
pub(super) struct Flags {
    forward: bool,
    backward: bool,
    leftward: bool,
    rightward: bool,
    middle_mouse_pressed: bool,
    #[bits(3)]
    __: u8,
}

impl_deref!(Flags in Arena => flags);

impl Screen for Arena {
    fn is_visible(&self) -> bool {
        true
    }

    fn set_visible(&mut self, _visible: bool) {}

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

    fn click_event(&mut self, button: MouseButton, state: ElementState, size: ScreenSize) -> InputAction {
        let cursor_pos = size.to_ui_scale(self.last_cursor_pos, SCREEN_SCALE);
        let mut is_in_comp_hitbox = false;
        let arena: p!(&<mut *, components> Arena) = p!(self);
        arena.mark_all_fields_as_used();
        let (components, mut arena) = arena.borrow_components();
        for c in components.iter() {
            let mut c = c.borrow_mut();
            if c.is_visible() && c.bounds().contains(cursor_pos) {
                if let InputAction::Consume = c.click_event(button, state, cursor_pos, p!(&mut arena)) {
                    return InputAction::Consume;
                }
                is_in_comp_hitbox = true;
            }
        }
        match button {
            MouseButton::Middle => {
                if state.is_pressed() {
                    if !is_in_comp_hitbox {
                        self.set_middle_mouse_pressed(true);
                    }
                } //
                else {
                    self.set_middle_mouse_pressed(false);
                }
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

    fn get_cursor(&self, size: ScreenSize) -> Option<CursorIcon> {
        if self.middle_mouse_pressed() {
            return Some(CursorIcon::Grabbing);
        }
        let cursor_pos = size.to_ui_scale(self.last_cursor_pos, SCREEN_SCALE);
        for c in self.components.iter() {
            let c = c.borrow();
            if c.is_visible() && c.bounds().contains(cursor_pos) && let Some(cursor) = c.get_cursor(cursor_pos) {
                return Some(cursor);
            }
        }
        None
    }

    fn keyboard_event(&mut self, event: KeyEvent) -> InputAction {
        match event.physical_key {
            PhysicalKey::Code(KeyCode::KeyW) => {
                self.set_forward(event.state.is_pressed());
                InputAction::Consume
            }
            PhysicalKey::Code(KeyCode::KeyA) => {
                self.set_leftward(event.state.is_pressed());
                InputAction::Consume
            }
            PhysicalKey::Code(KeyCode::KeyS) => {
                self.set_backward(event.state.is_pressed());
                InputAction::Consume
            }
            PhysicalKey::Code(KeyCode::KeyD) => {
                self.set_rightward(event.state.is_pressed());
                InputAction::Consume
            }
            #[cfg(debug_assertions)]
            PhysicalKey::Code(KeyCode::F4) if event.state.is_pressed() => {
                if let FrustumHolder::None = self.frustum.get() {
                    self.frustum.set(FrustumHolder::ShouldCapture);
                } //
                else {
                    self.frustum.set(FrustumHolder::None);
                }
                InputAction::Consume
            }
            #[cfg(debug_assertions)]
            PhysicalKey::Code(KeyCode::F3) if event.state.is_pressed() => {
                for c in self.components.iter() {
                    let mut c = c.borrow_mut();
                    if let Some(detector) = c.downcast_mut::<DetectorComponent>() {
                        detector.set_visible(!detector.is_visible());
                    }
                }
                InputAction::Consume
            }
            _ => InputAction::Pass,
        }
    }

    fn update(&mut self, dt: Duration, size: ScreenSize) {
        self.vel = Vector2::zero();
        self.vel.x += if_else!(self.rightward() => 1.0 ; 0.0);
        self.vel.x += if_else!(self.leftward() => -1.0 ; 0.0);
        self.vel.y += if_else!(self.forward() => 1.0 ; 0.0);
        self.vel.y += if_else!(self.backward() => -1.0 ; 0.0);
        self.vel *= self.zoom_level * 8.0;
        self.pos += self.vel * dt.as_secs_f32();
        self.zoom_timer = self.zoom_timer.saturating_sub(dt);
        for c in self.components.iter() {
            c.borrow_mut().update(dt, &self, size);
        }
        if !self.components[Components::SidePanelChar as usize].borrow().is_visible() {
            self.components[Components::ButtonChar as usize].borrow_mut().set_visible(true);
            self.components[Components::ButtonBrush as usize].borrow_mut().set_visible(true);
        }
    }

    fn render(&self, frame: &mut Frame, shaders: &ShaderManager, textures: &TextureManager, font: &mut FontSystem, size: ScreenSize) {
        frame.clear_colour(ColourU8(25, 25, 25, 255));
        self.draw_grid(frame, shaders, font, size);
        self.draw_ui(frame, shaders, textures, font, size);
    }
}

#[derive(Copy, Clone)]
pub enum FrustumHolder {
    None,
    ShouldCapture,
    Captured(Rect),
}

impl FrustumHolder {
    fn unwrap_or_else(self, f: impl FnOnce() -> Rect) -> Rect {
        match self {
            FrustumHolder::None | FrustumHolder::ShouldCapture => f(),
            FrustumHolder::Captured(frustum) => frustum,
        }
    }
}

impl Arena {
    pub(super) fn new() -> Self {
        const RIGHT_PANEL_TOP: f32 = {
            const NUM_BUTTONS: u32 = 2;
            (SCREEN_SCALE - NUM_BUTTONS as f32 * 10.0 - (NUM_BUTTONS - 1) as f32 * 1.0) / 2.0
        };
        let components = {
            let mut array = [const { MaybeUninit::uninit() }; Components::COUNT];
            for (i, c) in Components::iter().enumerate() {
                let comp: Box<RefCell<dyn Component>> = match c {
                    Components::DetectorSideButtons => {
                        Box::new(RefCell::new(DetectorComponent::new((0.0, RIGHT_PANEL_TOP - 1.0), Alignment::TopRight, (11.0, 23.0), Duration::from_secs(1))))
                    }
                    Components::DetectorTopButtons => {
                        Box::new(RefCell::new(DetectorComponent::new((4.0, 0.0), Alignment::TopLeft, (23.0, 11.0), Duration::from_secs(1))))
                    }
                    Components::ButtonChar => {
                        Box::new(RefCell::new(MovingButton::<{ Components::DetectorSideButtons as usize }>::new(TextureHandle::ButtonChar, (0.0, RIGHT_PANEL_TOP), Alignment::TopRight, (10.0, 10.0), (10.0, 0.0), |button, arena| {
                            button.visible = false;
                            arena.components[Components::ButtonBrush as usize].borrow_mut().set_visible(false);
                            arena.components[Components::SidePanelChar as usize].borrow_mut().set_visible(true);
                            arena.mark_all_fields_as_used();
                        })))
                    }
                    Components::ButtonBrush => {
                        Box::new(RefCell::new(MovingButton::<{ Components::DetectorSideButtons as usize }>::new(TextureHandle::ButtonBrush, (0.0, RIGHT_PANEL_TOP + 11.0), Alignment::TopRight, (10.0, 10.0), (10.0, 0.0), |button, _arena| {
                            info!("Clicked on {:?}", button.texture);
                        })))
                    }
                    Components::ButtonClose => {
                        Box::new(RefCell::new(MovingButton::<{ Components::DetectorTopButtons as usize }>::new(TextureHandle::ButtonClose, (5.0, 0.0), Alignment::TopLeft, (10.0, 10.0), (0.0, 10.0), |button, _arena| {
                            info!("Clicked on {:?}", button.texture);
                        })))
                    }
                    Components::ButtonSave => {
                        Box::new(RefCell::new(MovingButton::<{ Components::DetectorTopButtons as usize }>::new(TextureHandle::ButtonSave, (5.0 + 11.0, 0.0), Alignment::TopLeft, (10.0, 10.0), (0.0, 10.0), |button, _arena| {
                            info!("Clicked on {:?}", button.texture);
                        })))
                    }
                    Components::SidePanelChar => {
                        Box::new(RefCell::new(CharSidePanel::new((0.0, (100.0 - 20.0) / 2.0), Alignment::TopRight, (28.0, 20.0))))
                    }
                };
                array[i].write(comp);
            }
            array.into_iter().map(|c| unsafe {
                c.assume_init()
            }).next_array().unwrap()
        };
        Self {
            pos: Point2::origin(),
            vel: Vector2::zero(),
            zoom_level: 1.0,
            last_cursor_pos: Point2::origin(),
            flags: Flags::new(),
            frustum: Cell::new(FrustumHolder::None),
            zoom_timer: Duration::from_secs(0),
            components,
        }
    }

    fn draw_ui(&self, frame: &mut Frame, shaders: &ShaderManager, textures: &TextureManager, font: &mut FontSystem, size: ScreenSize) {
        let display = frame.display();
        let width = SCREEN_SCALE * size.aspect_ratio();
        let proj_matrix = ortho(
            0.0,
            width,
            0.0,
            SCREEN_SCALE,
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
                    VertexPosColour::new((width - text_width - 1.5, 0.5), colour),
                    VertexPosColour::new((width - 0.5, 0.5), colour),
                    VertexPosColour::new((width - text_width - 1.5, text_height - 0.5), colour),
                    VertexPosColour::new((width - 0.5, text_height - 0.5), colour),
                ]);
                stack.finish()
            };
            let uniforms = UniformProjView::new(proj_matrix, view_matrix);
            let mut draw_parameters = DrawParameters::default();
            draw_parameters.blend = Blend::alpha_blending();
            frame.draw(shaders.default(), vertex_buffer, NoIndices(TriangleStrip), &uniforms, &draw_parameters);
            font.render_text(frame, &zoom_level_text, HorizontalAlignment::Right(width - 1.0), VerticalAlignment::Bottom(1.0), 10.0, ColourU8(0, 255, 0, alpha), true, proj_matrix, view_matrix);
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
        for c in &self.components {
            let c = c.borrow();
            if c.is_visible() {
                c.render(frame, shaders, textures, font, proj_matrix, view_matrix);
            }
        }
    }

    fn draw_grid(&self, frame: &mut Frame, shaders: &ShaderManager, font: &mut FontSystem, size: ScreenSize) {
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
        let frustum = self.frustum.get().unwrap_or_else(|| Rect::new((self.pos.x - view_range * aspect_ratio, self.pos.y - view_range), (view_range * aspect_ratio * 2.0, view_range * 2.0)));
        if let FrustumHolder::ShouldCapture = self.frustum.get() {
            self.frustum.set(FrustumHolder::Captured(frustum));
        }
        let start = frustum.min().map(|x| x as i32 - 1);
        let end = frustum.max().map(|x| x as i32 + 1);
        let display = frame.display();
        let vertex_buffer = frame.setup_colour_vertex_buffer();
        const LINE_WIDTH: f32 = 0.05;
        let instance_buffer = {
            let mut buffer = frame.instance_quad_colour_buffer();
            let mut stack = buffer.stack();
            for x in start.x..=end.x {
                stack.push(InstanceQuadColour::new([LINE_WIDTH, (end.y - start.y) as f32], [x as f32 - LINE_WIDTH / 2.0, start.y as f32 - LINE_WIDTH / 2.0], ColourU8::WHITE));
            }
            for y in start.y..=end.y {
                stack.push(InstanceQuadColour::new([(end.x - start.x) as f32, LINE_WIDTH], [start.x as f32 - LINE_WIDTH / 2.0, y as f32 - LINE_WIDTH / 2.0], ColourU8::WHITE));
            }
            stack.finish()
        };
        frame.draw_indexed(shaders.colour(), (vertex_buffer, instance_buffer), NoIndices(TriangleStrip), &uniforms, &DrawParameters::default());
        if self.zoom_level <= 4.0 {
            let mut batch = font.render_in_batch(ColourU8(18, 245, 255, 255), false, proj_matrix, view_matrix);
            let instance_buffer = {
                let mut buffer = frame.instance_glyph_buffer();
                let mut stack = buffer.stack();
                for x in start.x..end.x {
                    for y in start.y..end.y {
                        batch.render_text(&format!("{}", x), HorizontalAlignment::Left(x as f32 + 0.05), VerticalAlignment::Bottom(y as f32 + 0.7), 0.75, &mut stack, display);
                    }
                }
                stack.finish()
            };
            batch.end_batch(frame, instance_buffer);
            let mut batch = font.render_in_batch(ColourU8(224, 166, 245, 255), false, proj_matrix, view_matrix);
            let instance_buffer = {
                let mut buffer = frame.instance_glyph_buffer();
                let mut stack = buffer.stack();
                for x in (start.x + 1)..(end.x + 1) {
                    for y in start.y..end.y {
                        batch.render_text(&format!("{}", y), HorizontalAlignment::Right(x as f32 - 0.05), VerticalAlignment::Bottom(y as f32 + 0.1), 0.75, &mut stack, display);
                    }
                }
                stack.finish()
            };
            batch.end_batch(frame, instance_buffer);
        }
    }
}

generate_component!(Component => &Arena, p!(&<mut *, components> Arena));

struct DetectorComponent {
    bounds: Rect,
    anchor: PositionAnchor,
    current_animation: Duration,
    total_duration: Duration,
    #[cfg(debug_assertions)]
    visible: bool,
}

impl Component for DetectorComponent {
    fn is_visible(&self) -> bool {
        #[cfg(debug_assertions)] {
            self.visible
        }
        #[cfg(not(debug_assertions))] {
            false
        }
    }

    fn set_visible(&mut self, visible: bool) {
        #[cfg(debug_assertions)] {
            self.visible = visible;
        }
    }

    fn bounds(&self) -> Rect {
        self.bounds
    }

    fn get_cursor(&self, _cursor_pos: Point2<f32>) -> Option<CursorIcon> {
        None
    }

    fn click_event(&mut self, _button: MouseButton, _state: ElementState, _cursor_pos: Point2<f32>, _parent: p!(&<mut *, components> Arena)) -> InputAction {
        InputAction::Pass
    }

    fn update(&mut self, dt: Duration, parent: &Arena, size: ScreenSize) {
        self.bounds.set_pos(self.anchor.get_absolute_pos(self.bounds.size(), Rect::new((0.0, 0.0), size.with_scale(SCREEN_SCALE))));
        let cursor = size.to_ui_scale(parent.last_cursor_pos, SCREEN_SCALE);
        if self.bounds.contains(cursor) {
            self.current_animation = (self.current_animation + dt).min(self.total_duration);
        } //
        else {
            self.current_animation = self.current_animation.saturating_sub(dt);
        }
    }

    fn render(&self, frame: &mut Frame, shaders: &ShaderManager, _textures: &TextureManager, _font: &FontSystem, proj: Matrix4<f32>, view: Matrix4<f32>) {
        if cfg!(debug_assertions) {
            let vertex_buffer = frame.setup_colour_vertex_buffer();
            let instance_buffer = {
                let mut buffer = frame.instance_quad_colour_buffer();
                let mut stack = buffer.stack();
                let alpha = (self.get_animation() * 255.0) as u8;
                stack.push_many([
                    InstanceQuadColour::line(LineLength::X(self.bounds.width()), 1.0, self.bounds.min(), ColourU8(255, 0, 0, alpha)),
                    InstanceQuadColour::line(LineLength::X(self.bounds.width()), 1.0, self.bounds.min_max(), ColourU8(255, 0, 0, alpha)),
                    InstanceQuadColour::line(LineLength::Y(self.bounds.height()), 1.0, self.bounds.min(), ColourU8(255, 0, 0, alpha)),
                    InstanceQuadColour::line(LineLength::Y(self.bounds.height()), 1.0, self.bounds.max_min(), ColourU8(255, 0, 0, alpha)),
                ]);
                stack.finish()
            };
            let draw_params = DrawParameters {
                blend: Blend::alpha_blending(),
                ..DrawParameters::default()
            };
            frame.draw_indexed(shaders.colour(), (vertex_buffer, instance_buffer), NoIndices(TriangleStrip), &UniformProjView::new(proj, view), &draw_params);
        }
    }
}

impl DetectorComponent {
    fn new(pos: impl Into<Point2<f32>>, anchor: Alignment, size: impl Into<Vector2<f32>>, duration: Duration) -> Self {
        let pos = pos.into();
        Self {
            anchor: PositionAnchor::new(pos, anchor),
            bounds: Rect::new(pos, size),
            current_animation: Duration::ZERO,
            total_duration: duration,
            #[cfg(debug_assertions)]
            visible: false,
        }
    }

    fn get_animation(&self) -> f32 {
        self.current_animation.as_secs_f32() / self.total_duration.as_secs_f32()
    }
}

struct MovingButton<const I: usize> {
    inner: MovingButtonInner<I>,
    on_press: fn(&mut MovingButtonInner<I>, p!(&<mut *, components> Arena)),
}

struct MovingButtonInner<const I: usize> {
    anchor: PositionAnchor,
    bounds: Rect,
    inactive_offset: Vector2<f32>,
    visible: bool,
    texture: TextureHandle,
}

impl_deref!(<(const I: usize)> MovingButtonInner<(I)> in MovingButton<(I)> => inner);

impl<const I: usize> Component for MovingButton<I> {
    fn is_visible(&self) -> bool {
        self.visible
    }

    fn set_visible(&mut self, visible: bool) {
        self.visible = visible;
    }

    fn bounds(&self) -> Rect {
        self.bounds
    }

    fn get_cursor(&self, _cursor_pos: Point2<f32>) -> Option<CursorIcon> {
        Some(CursorIcon::Pointer)
    }

    fn click_event(&mut self, button: MouseButton, state: ElementState, _cursor_pos: Point2<f32>, parent: p!(&<mut *, components> Arena)) -> InputAction {
        match button {
            MouseButton::Left => {
                if !state.is_pressed() {
                    (self.on_press)(&mut self.inner, parent);
                    InputAction::Consume
                } //
                else {
                    InputAction::Pass
                }
            }
            _ => InputAction::Pass
        }
    }

    fn update(&mut self, _dt: Duration, parent: &Arena, size: ScreenSize) {
        let animation = if let Some(detector) = parent.components.get(I) && let Some(detector) = detector.borrow().downcast_ref::<DetectorComponent>() {
            1.0 - detector.get_animation().ease_out_quart()
        } //
        else {
            error!("Couldn't find DetectorComponent at index {}", I);
            1.0
        };
        self.inner.bounds.set_pos(self.anchor.get_absolute_pos(self.bounds.size(), Rect::new((0.0, 0.0), size.with_scale(SCREEN_SCALE))) + animation * self.inactive_offset);
    }

    fn render(&self, frame: &mut Frame, shaders: &ShaderManager, textures: &TextureManager, _font: &FontSystem, proj: Matrix4<f32>, view: Matrix4<f32>) {
        let vertex_buffer = frame.setup_texture_vertex_buffer();
        let instance_buffer = {
            let mut buffer = frame.instance_quad_uv_buffer();
            let mut stack = buffer.stack();
            stack.push_many([
                InstanceQuadUv::new(self.bounds.size(), self.bounds.pos(), self.texture as u32),
            ]);
            stack.finish()
        };
        let draw_params = DrawParameters {
            blend: Blend::alpha_blending(),
            ..DrawParameters::default()
        };
        frame.draw_indexed(shaders.texture(), (vertex_buffer, instance_buffer), NoIndices(TriangleStrip), &UniformProjViewSampler::new(proj, view, textures.sampler()), &draw_params);
    }
}

impl<const I: usize> MovingButton<I> {
    fn new(texture: TextureHandle, pos: impl Into<Point2<f32>>, anchor: Alignment, size: impl Into<Vector2<f32>>, inactive_offset: impl Into<Vector2<f32>>, on_press: fn(&mut MovingButtonInner<I>, p!(&<mut *, components> Arena))) -> Self {
        let pos = pos.into();
        let anchor = PositionAnchor::new(pos, anchor);
        Self {
            inner: MovingButtonInner {
                texture,
                anchor,
                bounds: Rect::new(pos, size),
                inactive_offset: inactive_offset.into(),
                visible: true,
            },
            on_press,
        }
    }
}

mod char_side_panel {
    use super::*;
    use crate::colour::ColourPallet;
    use crate::gl::vertex_buffer::InstanceQuadColour;
    use enumeric::range_enum;
    use super_seq_macro::seq;

    #[derive(borrow::Partial)]
    #[module(crate::arena::char_side_panel)]
    pub(super) struct CharSidePanel {
        anchor: PositionAnchor,
        bounds: Rect,
        visible: bool,
        components: [Box<RefCell<dyn InnerComponent>>; InnerComponents::COUNT],
    }

    impl CharSidePanel {
        pub(super) fn new(pos: impl Into<Point2<f32>>, anchor: Alignment, size: impl Into<Vector2<f32>>) -> Self {
            let pos = pos.into();
            let components = {
                let mut array = [const { MaybeUninit::uninit() }; InnerComponents::COUNT];
                for (i, c) in InnerComponents::iter().enumerate() {
                    seq!(N in 1..=12 {
                        let comp: Box<RefCell<dyn InnerComponent>> = match c {
                            InnerComponents::ButtonOk => {
                                Box::new(RefCell::new(Button::new(TextureHandle::ButtonOk, (3.75, 2.5), Alignment::TopCentre, (5.0, 5.0), |button, parent| {
                                    info!("Clicked ok!");
                                })))
                            }
                            InnerComponents::ButtonCancel => {
                                Box::new(RefCell::new(Button::new(TextureHandle::ButtonCancel, (-3.75, 2.5), Alignment::TopCentre, (5.0, 5.0), |button, parent| {
                                    **parent.visible = false;
                                })))
                            }
                            #(
                                InnerComponents::ColourRainbow~N => {
                                    Box::new(RefCell::new(ColourButton::new(ColourPallet::get_rainbow_colour(N - 1), (2.0 + 2.0 * (N - 1) as f32, 8.0), Alignment::TopLeft, (2.0, 2.0), |button, parent| {
                                        info!("Clicked on colour {:?}", N);
                                    })))
                                }
                                InnerComponents::ColourDarkRainbow~N => {
                                    Box::new(RefCell::new(ColourButton::new(ColourPallet::get_dark_rainbow_colour(N - 1), (2.0 + 2.0 * (N - 1) as f32, 10.0), Alignment::TopLeft, (2.0, 2.0), |button, parent| {
                                        info!("Clicked on dark colour {:?}", N);
                                    })))
                                }
                                InnerComponents::ColourGreyscale~N => {
                                    Box::new(RefCell::new(ColourButton::new(ColourPallet::get_greyscale_colour(N - 1), (2.0 + 2.0 * (N - 1) as f32, 12.0), Alignment::TopLeft, (2.0, 2.0), |button, parent| {
                                        info!("Clicked on greyscale colour {:?}", N);
                                    })))
                                }
                            )*
                        };
                    });
                    array[i].write(comp);
                }
                array.into_iter().map(|x| unsafe {
                    x.assume_init()
                }).next_array().unwrap()
            };
            Self {
                anchor: PositionAnchor::new(pos, anchor),
                bounds: Rect::new(pos, size),
                visible: false,
                components,
            }
        }
    }

    impl Component for CharSidePanel {
        fn is_visible(&self) -> bool {
            self.visible
        }

        fn set_visible(&mut self, visible: bool) {
            self.visible = visible;
        }

        fn bounds(&self) -> Rect {
            self.bounds
        }

        fn get_cursor(&self, cursor_pos: Point2<f32>) -> Option<CursorIcon> {
            for c in &self.components {
                let c = c.borrow();
                if c.is_visible() && c.bounds().contains(cursor_pos) && let Some(cursor) = c.get_cursor(cursor_pos) {
                    return Some(cursor);
                }
            }
            None
        }

        fn click_event(&mut self, button: MouseButton, state: ElementState, cursor_pos: Point2<f32>, _parent: p!(&<mut *, components> Arena)) -> InputAction {
            let char_side_panel: p!(&<mut *, components> CharSidePanel) = p!(self);
            let (components, mut char_side_panel) = char_side_panel.borrow_components();
            for c in components {
                let mut c = c.borrow_mut();
                if c.is_visible() && c.bounds().contains(cursor_pos) && let InputAction::Consume = c.click_event(button, state, cursor_pos, p!(char_side_panel)) {
                    return InputAction::Consume;
                }
            }
            InputAction::Pass
        }

        fn update(&mut self, dt: Duration, _parent: &Arena, size: ScreenSize) {
            self.bounds.set_pos(self.anchor.get_absolute_pos(self.bounds.size(), Rect::new((0.0, 0.0), size.with_scale(SCREEN_SCALE))));
            for c in &self.components {
                c.borrow_mut().update(dt, &self, size);
            }
        }

        fn render(&self, frame: &mut Frame, shaders: &ShaderManager, textures: &TextureManager, font: &FontSystem, proj: Matrix4<f32>, view: Matrix4<f32>) {
            let vertex_buffer = frame.setup_colour_vertex_buffer();
            let instance_buffer = {
                let mut buffer = frame.instance_quad_colour_buffer();
                let mut stack = buffer.stack();
                stack.push(InstanceQuadColour::new(self.bounds.size(), self.bounds.pos(), ColourU8(24, 24, 24, 217)));
                stack.finish()
            };
            frame.draw_indexed(
                shaders.colour(),
                (vertex_buffer, instance_buffer),
                NoIndices(TriangleStrip),
                &UniformProjView::new(proj, view),
                &DrawParameters {
                    blend: Blend::alpha_blending(),
                    ..DrawParameters::default()
                },
            );
            for c in &self.components {
                if c.borrow().is_visible() {
                    c.borrow().render(frame, shaders, textures, font, proj, view);
                }
            }
        }
    }

    #[range_enum]
    #[derive(Copy, Clone, EnumCount, EnumIter)]
    enum InnerComponents {
        ButtonOk = 0,
        ButtonCancel,
        #[range(1..=12)]
        ColourRainbow,
        #[range(1..=12)]
        ColourDarkRainbow,
        #[range(1..=12)]
        ColourGreyscale,
    }

    generate_component!(InnerComponent => &CharSidePanel, p!(&<mut *, components> CharSidePanel));

    struct Button {
        inner: ButtonInner,
        on_press: fn(&mut ButtonInner, p!(&<mut *, components> CharSidePanel)),
    }

    struct ButtonInner {
        anchor: PositionAnchor,
        bounds: Rect,
        texture: TextureHandle,
    }

    impl_deref!(ButtonInner in Button => inner);

    impl InnerComponent for Button {
        fn is_visible(&self) -> bool {
            true
        }

        fn set_visible(&mut self, _visible: bool) {
            //Do nothing
        }

        fn bounds(&self) -> Rect {
            self.bounds
        }

        fn get_cursor(&self, _cursor_pos: Point2<f32>) -> Option<CursorIcon> {
            Some(CursorIcon::Pointer)
        }

        fn click_event(&mut self, button: MouseButton, state: ElementState, _cursor_pos: Point2<f32>, parent: p!(&<mut *, components> CharSidePanel)) -> InputAction {
            match button {
                MouseButton::Left => {
                    if !state.is_pressed() {
                        (self.on_press)(&mut self.inner, parent);
                        InputAction::Consume
                    } //
                    else {
                        InputAction::Pass
                    }
                }
                _ => InputAction::Pass
            }
        }

        fn update(&mut self, _dt: Duration, parent: &CharSidePanel, _size: ScreenSize) {
            self.inner.bounds.set_pos(self.anchor.get_absolute_pos(self.bounds.size(), parent.bounds));
        }

        fn render(&self, frame: &mut Frame, shaders: &ShaderManager, textures: &TextureManager, _font: &FontSystem, proj: Matrix4<f32>, view: Matrix4<f32>) {
            let vertex_buffer = frame.setup_texture_vertex_buffer();
            let instance_buffer = {
                let mut buffer = frame.instance_quad_uv_buffer();
                let mut stack = buffer.stack();
                stack.push_many([
                    InstanceQuadUv::new(self.bounds.size(), self.bounds.pos(), self.texture as u32),
                ]);
                stack.finish()
            };
            frame.draw_indexed(shaders.texture(), (vertex_buffer, instance_buffer), NoIndices(TriangleStrip), &UniformProjViewSampler::new(proj, view, textures.sampler()), &DrawParameters::default());
        }
    }

    impl Button {
        fn new(texture: TextureHandle, pos: impl Into<Point2<f32>>, anchor: Alignment, size: impl Into<Vector2<f32>>, on_press: fn(&mut ButtonInner, p!(&<mut *, components> CharSidePanel))) -> Self {
            let pos = pos.into();
            let anchor = PositionAnchor::new(pos, anchor);
            Self {
                inner: ButtonInner {
                    texture,
                    anchor,
                    bounds: Rect::new(pos, size),
                },
                on_press,
            }
        }
    }

    struct ColourButton {
        inner: ColourButtonInner,
        on_press: fn(&mut ColourButtonInner, p!(&<mut *, components> CharSidePanel)),
    }

    struct ColourButtonInner {
        anchor: PositionAnchor,
        bounds: Rect,
        colour: ColourU8,
    }

    impl_deref!(ColourButtonInner in ColourButton => inner);

    impl InnerComponent for ColourButton {
        fn is_visible(&self) -> bool {
            true
        }

        fn set_visible(&mut self, _visible: bool) {
            //Do nothing
        }

        fn bounds(&self) -> Rect {
            self.bounds
        }

        fn get_cursor(&self, _cursor_pos: Point2<f32>) -> Option<CursorIcon> {
            Some(CursorIcon::Pointer)
        }

        fn click_event(&mut self, button: MouseButton, state: ElementState, _cursor_pos: Point2<f32>, parent: p!(&<mut *, components> CharSidePanel)) -> InputAction {
            match button {
                MouseButton::Left => {
                    if !state.is_pressed() {
                        (self.on_press)(&mut self.inner, parent);
                        InputAction::Consume
                    } //
                    else {
                        InputAction::Pass
                    }
                }
                _ => InputAction::Pass
            }
        }

        fn update(&mut self, _dt: Duration, parent: &CharSidePanel, _size: ScreenSize) {
            self.inner.bounds.set_pos(self.anchor.get_absolute_pos(self.bounds.size(), parent.bounds));
        }

        fn render(&self, frame: &mut Frame, shaders: &ShaderManager, textures: &TextureManager, _font: &FontSystem, proj: Matrix4<f32>, view: Matrix4<f32>) {
            let vertex_buffer = frame.setup_colour_vertex_buffer();
            let instance_buffer = {
                let mut buffer = frame.instance_quad_colour_buffer();
                let mut stack = buffer.stack();
                stack.push_many([
                    InstanceQuadColour::new(self.bounds.size(), self.bounds.pos(), self.colour),
                ]);
                stack.finish()
            };
            frame.draw_indexed(shaders.colour(), (vertex_buffer, instance_buffer), NoIndices(TriangleStrip), &UniformProjView::new(proj, view), &DrawParameters::default());
        }
    }

    impl ColourButton {
        fn new(colour: impl Trait, pos: impl Into<Point2<f32>>, anchor: Alignment, size: impl Into<Vector2<f32>>, on_press: fn(&mut ColourButtonInner, p!(&<mut *, components> CharSidePanel))) -> Self {
            let pos = pos.into();
            let anchor = PositionAnchor::new(pos, anchor);
            Self {
                inner: ColourButtonInner {
                    colour: colour.as_colour_u8(),
                    anchor,
                    bounds: Rect::new(pos, size),
                },
                on_press,
            }
        }
    }
}

#[derive(Copy, Clone, EnumCount, EnumIter)]
#[repr(u8)]
enum Components {
    DetectorSideButtons = 0,
    DetectorTopButtons,
    ButtonChar,
    ButtonBrush,
    ButtonClose,
    ButtonSave,
    SidePanelChar,
}