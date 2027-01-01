use crate::colour::Colour;
use crate::font::{FontSystem, HorizontalAlignment, VerticalAlignment};
use crate::gl::frame::Frame;
use crate::gl::shader::{ShaderManager, UniformProjView, UniformProjViewSampler};
use crate::gl::vertex_buffer::{InstanceQuadColour, InstanceQuadUv};
use borrow::{partial as p, PartialHelper};
use glium::index::NoIndices;
use glium::index::PrimitiveType::TriangleStrip;
use glium::{Blend, DrawParameters};

#[derive(borrow::Partial)]
#[module(crate::gl::batch)]
pub struct BatchManager<'frame, 'display, 'buffer, 'shader> {
    frame: &'frame mut Frame<'display, 'buffer>,
    shaders: &'shader ShaderManager,
    current_batch: BatchHolder,
}

impl Drop for BatchManager<'_, '_, '_, '_> {
    fn drop(&mut self) {
        match self.current_batch.take() {
            BatchHolder::None => (),
            batch => self.partial_borrow().end_batch(batch),
        }
    }
}

impl<'frame, 'display, 'buffer, 'shader> BatchManager<'frame, 'display, 'buffer, 'shader> {
    pub fn new(frame: &'frame mut Frame<'display, 'buffer>, shaders: &'shader ShaderManager) -> Self {
        Self {
            frame,
            shaders,
            current_batch: BatchHolder::None,
        }
    }

    pub fn get_quad_colour(&mut self, uniform: UniformProjView, f: impl FnOnce(&mut QuadColourBatcher)) {
        let batch = match self.current_batch.take() {
            BatchHolder::None => None,
            BatchHolder::QuadColour(batch) if batch.uniform == uniform => Some(batch),
            batch => {
                self.partial_borrow().end_batch(batch);
                None
            }
        };
        let mut batch = batch.unwrap_or_else(|| {
            QuadColourBatcher {
                uniform,
                buffer: vec![],
            }
        });
        f(&mut batch);
        self.current_batch = BatchHolder::QuadColour(batch);
    }

    pub fn get_quad_texture(&mut self, uniform: UniformProjViewSampler<'static>, f: impl FnOnce(&mut QuadTextureBatcher)) {
        let batch = match self.current_batch.take() {
            BatchHolder::None => None,
            BatchHolder::QuadTexture(batch) if batch.uniform == uniform => Some(batch),
            batch => {
                self.partial_borrow().end_batch(batch);
                None
            }
        };
        let mut batch = batch.unwrap_or_else(|| {
            QuadTextureBatcher {
                uniform,
                buffer: vec![],
            }
        });
        f(&mut batch);
        self.current_batch = BatchHolder::QuadTexture(batch);
    }

    pub fn render_text(&mut self, font: &mut FontSystem, text: &str, hor_align: HorizontalAlignment, ver_align: VerticalAlignment, scale: f32, colour: impl Colour::Trait, has_outline: bool, proj: impl Into<[[f32; 4]; 4]>, view: impl Into<[[f32; 4]; 4]>) {
        match self.current_batch.take() {
            BatchHolder::None => (),
            batch => self.partial_borrow().end_batch(batch),
        }
        font.render_text(self.frame, text, hor_align, ver_align, scale, colour, has_outline, proj.into(), view.into());
    }
}

impl<'frame, 'display, 'buffer, 'shader> p!(<mut frame, shaders> BatchManager<'frame, 'display, 'buffer, 'shader>) {
    pub fn end_batch(&mut self, batch: BatchHolder) {
        match batch {
            BatchHolder::None => {
                //Do nothing
            }
            BatchHolder::QuadColour(batch) => {
                let vertex_buffer = self.frame.setup_colour_vertex_buffer();
                let instance_buffer = {
                    let mut buffer = self.frame.instance_quad_colour_buffer();
                    let mut stack = buffer.stack();
                    stack.push_slice(&batch.buffer);
                    stack.finish()
                };
                self.frame.draw_indexed(self.shaders.colour(), (vertex_buffer, instance_buffer), NoIndices(TriangleStrip), &batch.uniform, &DrawParameters {
                    blend: Blend::alpha_blending(),
                    ..DrawParameters::default()
                });
            }
            BatchHolder::QuadTexture(batch) => {
                let vertex_buffer = self.frame.setup_texture_vertex_buffer();
                let instance_buffer = {
                    let mut buffer = self.frame.instance_quad_uv_buffer();
                    let mut stack = buffer.stack();
                    stack.push_slice(&batch.buffer);
                    stack.finish()
                };
                self.frame.draw_indexed(self.shaders.texture(), (vertex_buffer, instance_buffer), NoIndices(TriangleStrip), &batch.uniform, &DrawParameters::default());
            }
        }
    }
}

pub enum BatchHolder {
    None,
    QuadColour(QuadColourBatcher),
    QuadTexture(QuadTextureBatcher),
}

impl BatchHolder {
    fn take(&mut self) -> Self {
        std::mem::replace(self, BatchHolder::None)
    }
}

pub struct QuadColourBatcher {
    uniform: UniformProjView,
    buffer: Vec<InstanceQuadColour>,
}

impl QuadColourBatcher {
    pub fn submit(&mut self, instance: InstanceQuadColour) {
        self.buffer.push(instance);
    }

    pub fn submit_slice(&mut self, slice: &[InstanceQuadColour]) {
        self.buffer.extend(slice);
    }
}

pub struct QuadTextureBatcher {
    uniform: UniformProjViewSampler<'static>,
    buffer: Vec<InstanceQuadUv>,
}

impl QuadTextureBatcher {
    pub fn submit(&mut self, instance: InstanceQuadUv) {
        self.buffer.push(instance);
    }

    pub fn submit_slice(&mut self, slice: &[InstanceQuadUv]) {
        self.buffer.extend(slice);
    }
}