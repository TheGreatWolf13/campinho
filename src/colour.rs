use crate::gl::frame::Frame;
use crate::gl::shader::{AsUniform, Shader, Uniform};
use crate::gl::vertex_buffer::VertexPos;
use crate::{mat4, vec2};
use glium::glutin::surface::WindowSurface;
use glium::index::NoIndices;
use glium::index::PrimitiveType::TriangleStrip;
use glium::uniforms::EmptyUniforms;
use glium::{uniform, Blend, Display, DrawParameters};
use super_seq_macro::seq;
use supertrait::*;

const fn hsv_to_rgb(hsv: (f32, f32, f32)) -> (f32, f32, f32) {
    let chroma = hsv.2 * hsv.1;
    let x = chroma * (1.0 - ((hsv.0 / 60.0) % 2.0 - 1.0).abs());
    let m = hsv.2 - chroma;
    let (r, g, b) = if hsv.0 < 60.0 {
        (chroma, x, 0.0)
    } //
    else if hsv.0 < 120.0 {
        (x, chroma, 0.0)
    } //
    else if hsv.0 < 180.0 {
        (0.0, chroma, x)
    } //
    else if hsv.0 < 240.0 {
        (0.0, x, chroma)
    } //
    else if hsv.0 < 300.0 {
        (x, 0.0, chroma)
    } //
    else {
        (chroma, 0.0, x)
    };
    (r + m, g + m, b + m)
}

#[supertrait]
pub trait Colour: Copy {
    const WHITE: Self;

    const fn r(&self) -> f32;

    const fn g(&self) -> f32;

    const fn b(&self) -> f32;

    const fn a(&self) -> f32;

    const fn from_hsv(hue: f32, saturation: f32, value: f32) -> Self;

    const fn as_array(self) -> [f32; 4] {
        [self.r(), self.g(), self.b(), self.a()]
    }

    const fn as_colour_u8(self) -> ColourU8;

    const fn as_colour_hex(self) -> ColourHex;
}

#[derive(Copy, Clone)]
pub struct ColourU8(pub u8, pub u8, pub u8, pub u8);

#[impl_supertrait]
impl Colour for ColourU8 {
    const WHITE: Self = ColourU8(255, 255, 255, 255);

    const fn r(&self) -> f32 {
        self.0 as f32 / 255.0
    }

    const fn g(&self) -> f32 {
        self.1 as f32 / 255.0
    }

    const fn b(&self) -> f32 {
        self.2 as f32 / 255.0
    }

    const fn a(&self) -> f32 {
        self.3 as f32 / 255.0
    }

    const fn from_hsv(hue: f32, saturation: f32, value: f32) -> Self {
        let (r, g, b) = hsv_to_rgb((hue, saturation, value));
        Self((r * 255.0) as u8, (g * 255.0) as u8, (b * 255.0) as u8, 255)
    }

    const fn as_colour_u8(self) -> ColourU8 {
        self
    }

    const fn as_colour_hex(self) -> ColourHex {
        ColourHex((self.3 as u32) << 24 | (self.0 as u32) << 16 | (self.1 as u32) << 8 | self.2 as u32)
    }
}

#[derive(Copy, Clone)]
pub struct ColourHex(pub u32);

#[impl_supertrait]
impl Colour for ColourHex {
    const WHITE: Self = ColourHex(0xFFFF_FFFF);

    const fn r(&self) -> f32 {
        ((self.0 >> 16) & 0xFF) as f32 / 255.0
    }

    const fn g(&self) -> f32 {
        ((self.0 >> 8) & 0xFF) as f32 / 255.0
    }

    const fn b(&self) -> f32 {
        ((self.0 >> 0) & 0xFF) as f32 / 255.0
    }

    const fn a(&self) -> f32 {
        ((self.0 >> 24) & 0xFF) as f32 / 255.0
    }

    const fn from_hsv(hue: f32, saturation: f32, value: f32) -> Self {
        let (r, g, b) = hsv_to_rgb((hue, saturation, value));
        let (r, g, b) = ((r * 255.0) as u32, (g * 255.0) as u32, (b * 255.0) as u32);
        Self(0xFF00_0000 | r << 16 | g << 8 | b)
    }

    const fn as_colour_u8(self) -> ColourU8 {
        ColourU8((self.0 >> 16 & 0xff) as u8, (self.0 >> 8 & 0xff) as u8, (self.0 & 0xff) as u8, (self.0 >> 24 & 0xff) as u8)
    }

    const fn as_colour_hex(self) -> ColourHex {
        self
    }
}

pub struct ColourManager {
    shader: Shader<VertexPos, ColourWheelUniform>,
}

impl ColourManager {
    pub fn new(display: &Display<WindowSurface>) -> Self {
        let shader = {
            let vs = r#"
                #version 330

                in vec3 pos;
                out vec2 v_pos;

                uniform mat4 proj;
                uniform mat4 view;

                void main() {
                   gl_Position = proj * view * vec4(pos, 1.0);
                    v_pos = pos.xy;
                }
            "#;
            let fs = r#"
                #version 330

                in vec2 v_pos;
                out vec4 color;

                uniform vec2 centre;
                uniform float radius;
                uniform float value;

                vec3 hsv2rgb(vec3 c) {
                    vec4 k = vec4(1.0, 2.0 / 3.0, 1.0 / 3.0, 3.0);
                    vec3 p = abs(fract(c.xxx + k.xyz) * 6.0 - k.www);
                    return c.z * mix(k.xxx, clamp(p - k.xxx, 0.0, 1.0), c.y);
                }

                void main() {
                    vec2 deltas = v_pos - centre;
                    float dist_sqr = deltas.x * deltas.x + deltas.y * deltas.y;
                    if (dist_sqr > radius * radius) {
                        discard;
                    }
                    float hue = atan(deltas.y, -deltas.x) / (2 * 3.141592653589);
                    float sat = sqrt(dist_sqr) / radius;
                    vec3 rgb = hsv2rgb(vec3(hue, sat, value));
                    color = vec4(rgb, 1.0);
                }
            "#;
            Shader::new(&display, vs, fs)
        };
        Self {
            shader
        }
    }

    pub fn draw(&self, frame: &mut Frame, value: f32, centre: vec2!(impl f32), radius: f32, proj: mat4!(impl f32), view: mat4!(impl f32)) {
        let vertex_buffer = {
            let mut buffer = frame.vertex_pos_buffer();
            let mut stack = buffer.stack();
            stack.push_many([
                VertexPos::new((-radius, -radius)),
                VertexPos::new((radius, -radius)),
                VertexPos::new((-radius, radius)),
                VertexPos::new((radius, radius)),
            ]);
            stack.finish()
        };
        let uniforms = ColourWheelUniform::new(proj, view, centre, radius, value);
        frame.draw(&self.shader, vertex_buffer, NoIndices(TriangleStrip), &uniforms, &DrawParameters {
            blend: Blend::alpha_blending(),
            ..DrawParameters::default()
        });
    }
}

#[derive(PartialEq)]
struct ColourWheelUniform(mat4!(f32), mat4!(f32), vec2!(f32), f32, f32);

impl ColourWheelUniform {
    pub fn new(proj: mat4!(impl f32), view: mat4!(impl f32), centre: vec2!(impl f32), radius: f32, value: f32) -> Self {
        Self(proj.into(), view.into(), centre.into(), radius, value)
    }
}

impl AsUniform for ColourWheelUniform {
    type Output = Uniform<f32, Uniform<f32, Uniform<[f32; 2], Uniform<[[f32; 4]; 4], Uniform<[[f32; 4]; 4], EmptyUniforms>>>>>;

    fn as_uniform(&self) -> Self::Output {
        uniform! {
            proj: self.0,
            view: self.1,
            centre: self.2,
            radius: self.3,
            value: self.4
        }
    }
}

seq!(N in 0..12 {
    pub const RAINBOW_ROW: [ColourU8; 12] = [
        #(
            ColourU8::from_hsv((N * 30) as f32, 1.0, 1.0),
        )*
    ];
});

seq!(N in 0..12 {
    pub const DARK_RAINBOW_ROW: [ColourU8; 12] = [
        #(
            ColourU8::from_hsv((N * 30) as f32, 1.0, 0.5),
        )*
    ];
});

seq!(N in 0..12 {
    pub const GREY_ROW: [ColourU8; 12] = [
        #(
            ColourU8::from_hsv(0.0, 0.0, N as f32 / 11.0),
        )*
    ];
});

pub struct ColourPallet {
    colour_manager: &'static ColourManager,
    current_colour: ColourU8,
}

impl ColourPallet {
    pub fn new(colour_manager: &'static ColourManager) -> Self {
        Self {
            colour_manager,
            current_colour: ColourU8::WHITE,
        }
    }

    pub fn get_rainbow_colour(index: u8) -> ColourU8 {
        RAINBOW_ROW[index as usize]
    }

    pub fn get_dark_rainbow_colour(index: u8) -> ColourU8 {
        DARK_RAINBOW_ROW[index as usize]
    }

    pub fn get_greyscale_colour(index: u8) -> ColourU8 {
        GREY_ROW[index as usize]
    }
}