use crate::atlas::TextureAtlas;
use crate::colour::Colour;
use crate::font::BakedGlyph::{Empty, Glyph};
use crate::gl::shader::ShaderInstanced;
use crate::gl::vertex_buffer::{BufferMark, WritableVertexBufferStack};
use crate::{impl_uniforms, Frame};
use ab_glyph::{point, Font, FontVec, GlyphId, PxScale, PxScaleFont, Rect, ScaleFont};
use glium::glutin::surface::WindowSurface;
use glium::index::{NoIndices, PrimitiveType};
use glium::texture::{Texture2dArray, UncompressedFloatFormat};
use glium::uniforms::{EmptyUniforms, Sampler, UniformsStorage};
use glium::{implement_vertex, uniform, Blend, Display, DrawParameters};
use log::warn;
use nohash_hasher::BuildNoHashHasher;
use std::cell::RefCell;
use std::collections::HashMap;

const SCALE: f32 = 1024.0;

pub struct FontSystem {
    glyph_shader: ShaderInstanced<GlyphVertex, InstanceGlyph, GlyphUniform<'static>>,
    font: PxScaleFont<FontVec>,
    glyph_ids_and_advances: RefCell<HashMap<u32, (GlyphId, f32), BuildNoHashHasher<u32>>>,
    atlas: RefCell<TextureAtlas>,
    glyphs: RefCell<Vec<Option<BakedGlyph>>>,
}

#[derive(Copy, Clone)]
pub enum HorizontalAlignment {
    Left(f32),
    Center(f32),
    Right(f32),
}

#[derive(Copy, Clone)]
pub enum VerticalAlignment {
    Top(f32),
    Center(f32),
    Bottom(f32),
}

enum BakedGlyph {
    Empty,
    Glyph(u32, Rect),
}

impl FontSystem {
    pub fn new(display: &Display<WindowSurface>) -> Self {
        let glyphs = {
            let mut vec = vec![];
            vec.resize_with(u16::MAX as usize + 1, || None);
            RefCell::new(vec)
        };
        let glyph_shader = {
            let vs = r#"
                #version 140

                uniform mat4 proj;
                uniform mat4 view;

                in vec2 pos;
                in vec2 offset;
                in vec2 scale;
                in vec2 uv_scale;
                in uint layer;

                out vec2 v_uv;
                flat out uint v_layer;

                void main() {
                    v_uv = pos * uv_scale;
                    v_layer = layer;
                    vec2 transformed_pos = pos * scale + offset;
                    gl_Position = proj * view * vec4(transformed_pos, 0.0, 1.0);
                }
            "#;
            let fs = r#"
                #version 140

                in vec2 v_uv;
                flat in uint v_layer;

                uniform sampler2DArray tex;
                uniform vec4 colour;

                out vec4 frag_colour;

                void main() {
                    frag_colour = vec4(colour.r, colour.g, colour.b, colour.a * texture(tex, vec3(v_uv, v_layer)).r);
                }
            "#;
            ShaderInstanced::new(display, vs, fs)
        };
        Self {
            glyphs,
            atlas: RefCell::new(TextureAtlas::new(display, UncompressedFloatFormat::U8, 256, 256, 8)),
            glyph_shader,
            font: FontVec::try_from_vec(Vec::from(include_bytes!("../res/JetBrainsMono-Regular.ttf"))).unwrap().into_scaled(PxScale::from(SCALE)),
            glyph_ids_and_advances: RefCell::new(HashMap::with_hasher(BuildNoHashHasher::new())),
        }
    }

    pub fn render_text(&self, frame: &mut Frame, text: &str, hor_align: HorizontalAlignment, ver_align: VerticalAlignment, scale: f32, colour: impl Colour, proj: impl Into<[[f32; 4]; 4]>, view: impl Into<[[f32; 4]; 4]>) {
        let display = frame.display();
        let mut batch = self.render_in_batch(colour, proj, view);
        let instance_buffer = {
            let mut buffer = frame.instance_glyph_buffer();
            let mut stack = buffer.stack();
            batch.render_text(text, hor_align, ver_align, scale, &mut stack, display);
            stack.finish()
        };
        batch.end_batch(frame, instance_buffer);
    }

    pub fn render_in_batch<C: Colour, P: Into<[[f32; 4]; 4]>, V: Into<[[f32; 4]; 4]>>(&'_ self, colour: C, proj: P, view: V) -> FontRenderBatch<'_, C, P, V> {
        FontRenderBatch {
            font: &self,
            proj,
            view,
            colour,
        }
    }

    fn bake_glyphs(&self, text: &str, display: &Display<WindowSurface>) -> f32 {
        let mut x_span = 0.0;
        for c in text.chars() {
            let (id, advance) = *self.glyph_ids_and_advances.borrow_mut().entry(c as u32).or_insert_with_key(|c| {
                let c = unsafe {
                    char::from_u32_unchecked(*c)
                };
                let id = self.font.glyph_id(c);
                (id, self.font.h_advance(id))
            });
            self.glyphs.borrow_mut()[id.0 as usize].get_or_insert_with(|| {
                let glyph = self.font.outline_glyph(id.with_scale_and_position(PxScale::from(SCALE), point(0.0, 0.0)));
                if let Some(glyph) = glyph {
                    let bounds = glyph.px_bounds();
                    let w = bounds.width() as usize;
                    let h = bounds.height() as usize;
                    let mut pixels = vec![0; w * h];
                    glyph.draw(|x, y, coverage| {
                        let px = y as usize * w + x as usize;
                        pixels[px] = (coverage * 255.0) as u8;
                    });
                    let layer = self.atlas.borrow_mut().store_texture(display, &pixels, w as u32, h as u32);
                    Glyph(layer, bounds)
                } //
                else {
                    if c != ' ' {
                        warn!("Glyph for '{c}' not found!");
                    }
                    Empty
                }
            });
            x_span += advance;
        }
        x_span
    }

    pub fn width_and_height(&self, text: &str, scale: f32, display: &Display<WindowSurface>) -> (f32, f32) {
        let x_spam = self.bake_glyphs(text, display) * (scale / SCALE / 2.0);
        let y_spam = scale / 2.0;
        (x_spam, y_spam)
    }

    fn render_text_in_batch(&self, text: &str, hor_align: HorizontalAlignment, ver_align: VerticalAlignment, scale: f32, stack: &mut WritableVertexBufferStack<InstanceGlyph>, display: &Display<WindowSurface>) {
        let x_span = self.bake_glyphs(text, display);
        let scale = scale / SCALE / 2.0;
        let mut x = match hor_align {
            HorizontalAlignment::Left(x) => x,
            HorizontalAlignment::Center(x) => x - x_span / 2.0 * scale,
            HorizontalAlignment::Right(x) => x - x_span * scale,
        };
        let y = match ver_align {
            VerticalAlignment::Top(y) => y - (SCALE * scale),
            VerticalAlignment::Center(y) => y - (SCALE * scale / 2.0),
            VerticalAlignment::Bottom(y) => y,
        };
        for c in text.chars() {
            let (id, advance) = self.glyph_ids_and_advances.borrow()[&(c as u32)];
            let glyph = &self.glyphs.borrow()[id.0 as usize];
            let glyph = glyph.as_ref().unwrap();
            if let Glyph(layer, bounds) = glyph {
                {
                    let x_size = bounds.width() / self.atlas.borrow().width() as f32;
                    let y_size = bounds.height() / self.atlas.borrow().height() as f32;
                    stack.push(InstanceGlyph::new([x + bounds.min.x * scale, y - bounds.min.y * scale], [bounds.width() * scale, -bounds.height() * scale], [x_size, y_size], *layer));
                }
            }
            x += advance * scale;
        }
    }
}

#[derive(Clone, Copy)]
pub struct GlyphVertex {
    pos: [f32; 2],
}

impl GlyphVertex {
    fn new(x: f32, y: f32) -> Self {
        GlyphVertex {
            pos: [x, y],
        }
    }
}

#[derive(Copy, Clone)]
pub struct InstanceGlyph {
    layer: u32,
    uv_scale: [f32; 2],
    scale: [f32; 2],
    offset: [f32; 2],
}

impl InstanceGlyph {
    fn new(offset: [f32; 2], scale: [f32; 2], uv_scale: [f32; 2], layer: u32) -> Self {
        Self {
            layer,
            uv_scale,
            scale,
            offset,
        }
    }
}

implement_vertex!(GlyphVertex, pos);
implement_vertex!(InstanceGlyph, uv_scale, scale, offset, layer);

pub struct FontRenderBatch<'font_system, C: Colour, P: Into<[[f32; 4]; 4]>, V: Into<[[f32; 4]; 4]>> {
    font: &'font_system FontSystem,
    proj: P,
    view: V,
    colour: C,
}

impl<'font_system, 'frame, 'display, C: Colour, P: Into<[[f32; 4]; 4]>, V: Into<[[f32; 4]; 4]>> FontRenderBatch<'font_system, C, P, V> {
    pub fn render_text(&mut self, text: &str, hor_align: HorizontalAlignment, ver_align: VerticalAlignment, scale: f32, stack: &mut WritableVertexBufferStack<InstanceGlyph>, display: &Display<WindowSurface>) {
        self.font.render_text_in_batch(text, hor_align, ver_align, scale, stack, display);
    }

    pub fn end_batch(self, frame: &mut Frame, instance_buffer: BufferMark<InstanceGlyph>) {
        let draw_params = {
            let mut params = DrawParameters::default();
            params.blend = Blend::alpha_blending();
            params
        };
        let atlas = self.font.atlas.borrow();
        let sampler = atlas.sampler();
        let uniforms = GlyphUniform::new(self.proj, self.view, self.colour, sampler);
        let vertex_buffer = {
            let mut buffer = frame.glyph_vertex_buffer();
            let mut stack = buffer.stack();
            stack.push_many([
                GlyphVertex::new(0.0, 0.0),
                GlyphVertex::new(1.0, 0.0),
                GlyphVertex::new(0.0, 1.0),
                GlyphVertex::new(1.0, 1.0),
            ]);
            stack.finish()
        };
        frame.draw_indexed(
            &self.font.glyph_shader,
            (vertex_buffer, instance_buffer),
            NoIndices(PrimitiveType::TriangleStrip),
            &uniforms,
            &draw_params,
        );
    }
}

pub struct GlyphUniform<'sampler>(UniformsStorage<'static, Sampler<'sampler, Texture2dArray>, UniformsStorage<'static, [f32; 4], UniformsStorage<'static, [[f32; 4]; 4], UniformsStorage<'static, [[f32; 4]; 4], EmptyUniforms>>>>);

impl<'sampler> GlyphUniform<'sampler> {
    pub fn new(proj: impl Into<[[f32; 4]; 4]>, view: impl Into<[[f32; 4]; 4]>, colour: impl Colour, sampler: Sampler<'sampler, Texture2dArray>) -> Self {
        Self(uniform! {
            proj: proj.into(),
            view: view.into(),
            colour: [colour.r(), colour.g(), colour.b(), colour.a()],
            tex: sampler,
        })
    }
}

impl_uniforms!(GlyphUniform<'_>);