use crate::atlas::{Layer, TextureAtlas};
use crate::colour::Colour;
use crate::font::BakedGlyph::{Empty, Glyph};
use crate::gl::shader::{AsUniform, ShaderInstanced, Uniform};
use crate::gl::vertex_buffer::{BufferMark, WritableVertexBufferStack};
use crate::{if_else, mat4, vec2, vec4, Frame};
use ab_glyph::{point, Font, FontVec, GlyphId, PxScale, PxScaleFont, Rect, ScaleFont};
use glium::glutin::surface::WindowSurface;
use glium::index::{NoIndices, PrimitiveType};
use glium::texture::{Texture2dArray, UncompressedFloatFormat};
use glium::uniforms::{EmptyUniforms, Sampler};
use glium::{implement_vertex, uniform, Blend, Display, DrawParameters, GlObject};
use log::{error, warn};
use nohash_hasher::BuildNoHashHasher;
use sdfer::esdt::Params;
use sdfer::{Image2d, Unorm8};
use std::collections::HashMap;
use std::ops::Index;
use std::sync::mpsc;
use std::sync::mpsc::{Receiver, Sender};
use std::thread;

const SCALE: f32 = 1024.0;
const GLYPH_BORDER: f32 = 128.0;

pub struct FontSystem {
    glyph_shader: ShaderInstanced<GlyphVertex, InstanceGlyph, GlyphUniform<'static>>,
    font: PxScaleFont<FontVec>,
    glyph_ids_and_advances: HashMap<u32, (GlyphId, f32), BuildNoHashHasher<u32>>,
    atlas: TextureAtlas,
    glyphs: Vec<Option<BakedGlyph>>,
    ready_glyphs: Receiver<(Layer, Vec<(u8, u8)>)>,
    send_handle: Sender<(Layer, Vec<(u8, u8)>)>,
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
            vec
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

                uniform sampler2DArray tex;
                uniform vec4 colour;
                uniform bool has_outline;

                in vec2 v_uv;
                flat in uint v_layer;

                out vec4 frag_colour;

                void main() {
                    vec4 sampled = texture(tex, vec3(v_uv, v_layer));
                    float colour_mul = sampled.r * float(has_outline) + float(!has_outline);
                    float alpha_mul = sampled.g * float(has_outline) + sampled.r * float(!has_outline);
                    frag_colour = vec4(colour.r * colour_mul, colour.g * colour_mul, colour.b * colour_mul, colour.a * alpha_mul);
                }
            "#;
            ShaderInstanced::new(display, vs, fs)
        };
        let (sender, receiver) = mpsc::channel();
        Self {
            glyphs,
            atlas: TextureAtlas::new(display, UncompressedFloatFormat::U8U8, 1024, 1024, 32),
            glyph_shader,
            font: FontVec::try_from_vec(Vec::from(include_bytes!("../res/JetBrainsMono-Regular.ttf"))).unwrap().into_scaled(PxScale::from(SCALE)),
            glyph_ids_and_advances: HashMap::with_hasher(BuildNoHashHasher::new()),
            ready_glyphs: receiver,
            send_handle: sender,
        }
    }

    pub fn render_text(&mut self, frame: &mut Frame, text: &str, hor_align: HorizontalAlignment, ver_align: VerticalAlignment, scale: f32, colour: impl Colour::Trait, has_outline: bool, proj: impl Into<[[f32; 4]; 4]>, view: impl Into<[[f32; 4]; 4]>) {
        let display = frame.display();
        let mut batch = self.render_in_batch(colour, has_outline, proj, view);
        let instance_buffer = {
            let mut buffer = frame.instance_glyph_buffer();
            let mut stack = buffer.stack();
            batch.render_text(text, hor_align, ver_align, scale, &mut stack, display);
            stack.finish()
        };
        batch.end_batch(frame, instance_buffer);
    }

    pub fn render_in_batch<C: Colour::Trait, P: Into<mat4!(f32)>, V: Into<mat4!(f32)>>(&'_ mut self, colour: C, has_outline: bool, proj: P, view: V) -> FontRenderBatch<'_, C, P, V> {
        FontRenderBatch {
            font: self,
            proj,
            view,
            colour,
            has_outline,
        }
    }

    fn bake_glyphs(&mut self, text: &str, display: &Display<WindowSurface>) -> f32 {
        match self.ready_glyphs.try_recv() {
            Ok((layer, pixels)) => {
                self.atlas.write_promised_texture(display, &pixels, layer);
            }
            _ => {
                //Do nothing
            }
        }
        let mut x_span = 0.0;
        for c in text.chars() {
            let (id, advance) = *self.glyph_ids_and_advances.entry(c as u32).or_insert_with_key(|c| {
                let c = unsafe {
                    char::from_u32_unchecked(*c)
                };
                let id = self.font.glyph_id(c);
                (id, self.font.h_advance(id))
            });
            self.glyphs[id.0 as usize].get_or_insert_with(|| {
                let glyph = self.font.outline_glyph(id.with_scale_and_position(PxScale::from(SCALE), point(0.0, 0.0)));
                if let Some(glyph) = glyph {
                    let bounds = glyph.px_bounds();
                    let w = (bounds.width() + GLYPH_BORDER) as usize;
                    let h = (bounds.height() + GLYPH_BORDER) as usize;
                    let layer = self.atlas.promise_texture(display, w as u32, h as u32);
                    let layer_id = layer.get_id();
                    let sender = self.send_handle.clone();
                    thread::spawn(move || {
                        let mut pixels = vec![0u8; w * h];
                        glyph.draw(|x, y, coverage| {
                            let px = (y as usize + (GLYPH_BORDER / 2.0) as usize) * w + (x as usize + (GLYPH_BORDER / 2.0) as usize);
                            pixels[px] = (coverage * 255.0) as u8;
                        });
                        let sdf = {
                            let mut image = Image2d::from_storage(w, h, pixels.iter().map(|x| Unorm8::from_bits(*x)).collect::<Vec<_>>());
                            let params = Params {
                                radius: GLYPH_BORDER / 2.0,
                                solidify: false,
                                pad: 0,
                                preprocess: true,
                                ..Params::default()
                            };
                            let sdf = sdfer::esdt::glyph_to_sdf(&mut image, params, None);
                            sdf.0
                        };
                        let mut pixels_and_distance = vec![(0u8, 0u8); pixels.len()];
                        for x in 0..w {
                            for y in 0..h {
                                let x1 = sdf.index((x, y)).to_bits();
                                pixels_and_distance[x + y * w].0 = pixels[x + y * w];
                                pixels_and_distance[x + y * w].1 = if_else!(x1 > 0 => 255 ; 0);
                            }
                        }
                        if let Err(e) = sender.send((layer, pixels_and_distance)) {
                            error!("Error while sending glyph to Main Thread: {e}");
                        }
                    });
                    Glyph(layer_id, bounds)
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

    pub fn width_and_height(&mut self, text: &str, scale: f32, display: &Display<WindowSurface>) -> (f32, f32) {
        let x_spam = self.bake_glyphs(text, display) * (scale / SCALE / 2.0);
        let y_spam = scale / 2.0;
        (x_spam, y_spam)
    }

    fn render_text_in_batch(&mut self, text: &str, hor_align: HorizontalAlignment, ver_align: VerticalAlignment, scale: f32, stack: &mut WritableVertexBufferStack<InstanceGlyph>, display: &Display<WindowSurface>) {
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
            let (id, advance) = self.glyph_ids_and_advances[&(c as u32)];
            let glyph = &self.glyphs[id.0 as usize];
            let glyph = glyph.as_ref().unwrap();
            if let Glyph(layer, bounds) = glyph {
                let x_size = (bounds.width() + GLYPH_BORDER) / self.atlas.width() as f32;
                let y_size = (bounds.height() + GLYPH_BORDER) / self.atlas.height() as f32;
                stack.push(InstanceGlyph::new([x + (bounds.min.x - GLYPH_BORDER / 2.0) * scale, y - (bounds.min.y - GLYPH_BORDER / 2.0) * scale], [(bounds.width() + GLYPH_BORDER) * scale, -(bounds.height() + GLYPH_BORDER) * scale], [x_size, y_size], *layer));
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
    uv_scale: vec2!(f32),
    scale: vec2!(f32),
    offset: vec2!(f32),
}

impl InstanceGlyph {
    fn new(offset: vec2!(f32), scale: vec2!(f32), uv_scale: vec2!(f32), layer: u32) -> Self {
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

pub struct FontRenderBatch<'font_system, C: Colour::Trait, P: Into<mat4!(f32)>, V: Into<mat4!(f32)>> {
    font: &'font_system mut FontSystem,
    proj: P,
    view: V,
    colour: C,
    has_outline: bool,
}

impl<'font_system, 'frame, 'display, C: Colour::Trait, P: Into<mat4!(f32)>, V: Into<mat4!(f32)>> FontRenderBatch<'font_system, C, P, V> {
    pub fn render_text(&mut self, text: &str, hor_align: HorizontalAlignment, ver_align: VerticalAlignment, scale: f32, stack: &mut WritableVertexBufferStack<InstanceGlyph>, display: &Display<WindowSurface>) {
        self.font.render_text_in_batch(text, hor_align, ver_align, scale, stack, display);
    }

    pub fn end_batch(self, frame: &mut Frame, instance_buffer: BufferMark<InstanceGlyph>) {
        let draw_params = {
            let mut params = DrawParameters::default();
            params.blend = Blend::alpha_blending();
            params
        };
        let sampler = self.font.atlas.sampler();
        let uniforms = GlyphUniform::new(self.proj, self.view, self.colour, sampler, self.has_outline);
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

pub struct GlyphUniform<'sampler>(mat4!(f32), mat4!(f32), vec4!(f32), bool, Sampler<'sampler, Texture2dArray>);

impl<'sampler> GlyphUniform<'sampler> {
    pub fn new(proj: mat4!(impl f32), view: mat4!(impl f32), colour: impl Colour::Trait, sampler: Sampler<'sampler, Texture2dArray>, has_outline: bool) -> Self {
        Self(proj.into(), view.into(), [colour.r(), colour.g(), colour.b(), colour.a()], has_outline, sampler)
    }
}

impl<'sampler> AsUniform for GlyphUniform<'sampler> {
    type Output = Uniform<Sampler<'sampler, Texture2dArray>, Uniform<bool, Uniform<vec4!(f32), Uniform<mat4!(f32), Uniform<mat4!(f32), EmptyUniforms>>>>>;

    fn as_uniform(&self) -> Self::Output {
        uniform! {
            proj: self.0,
            view: self.1,
            colour: self.2,
            has_outline: self.3,
            tex: self.4,
        }
    }
}

impl PartialEq for GlyphUniform<'_> {
    fn eq(&self, other: &Self) -> bool {
        self.0 == other.0 && self.1 == other.1 && self.2 == other.2 && self.3 == other.3 && self.4.0.get_id() == other.4.0.get_id() && self.4.1 == other.4.1
    }
}