use crate::gl::vertex_buffer::{InstanceQuadColour, InstanceQuadUv, VertexPos, VertexPosColour, VertexPosUv};
use crate::mat4;
use glium::glutin::surface::WindowSurface;
use glium::texture::Texture2dArray;
use glium::uniforms::{EmptyUniforms, Sampler, Uniforms, UniformsStorage};
use glium::{uniform, Display, GlObject, Program, Vertex};
use std::marker::PhantomData;

pub struct ShaderManager {
    colour_shader: ShaderInstanced<VertexPos, InstanceQuadColour, UniformProjView>,
    default_shader: Shader<VertexPosColour, UniformProjView>,
    texture_shader: ShaderInstanced<VertexPosUv, InstanceQuadUv, UniformProjViewSampler<'static>>,
}

impl ShaderManager {
    pub fn new(display: &Display<WindowSurface>) -> Self {
        Self {
            colour_shader: ShaderInstanced::new(
                display,
                r#"
                    #version 330

                    uniform mat4 proj;
                    uniform mat4 view;

                    in vec2 pos;
                    in vec4 colour;
                    in vec2 scale;
                    in vec2 offset;

                    out vec4 v2f_colour;

                    void main() {
                        vec2 transformed_pos = pos * scale + offset;
                        gl_Position = proj * view * vec4(transformed_pos, 0.0, 1.0);
                        v2f_colour = colour;
                    }
                "#,
                r#"
                    #version 330

                    in vec4 v2f_colour;
                    out vec4 colour;

                    void main() {
                        colour = v2f_colour;
                    }
                "#,
            ),
            default_shader: Shader::new(
                display,
                r#"
                    #version 330

                    uniform mat4 proj;
                    uniform mat4 view;

                    in vec2 pos;
                    in vec4 colour;

                    out vec4 v2f_colour;

                    void main() {
                        gl_Position = proj * view * vec4(pos, 0.0, 1.0);
                        v2f_colour = colour;
                    }
                "#,
                r#"
                    #version 330

                    in vec4 v2f_colour;

                    out vec4 colour;

                    void main() {
                        colour = v2f_colour;
                    }
                "#,
            ),
            texture_shader: ShaderInstanced::new(
                display,
                r#"
                    #version 330

                    uniform mat4 proj;
                    uniform mat4 view;

                    in vec2 pos;
                    in vec2 uv;

                    in vec2 scale;
                    in vec2 offset;
                    in uint layer;

                    out vec2 _uv;
                    flat out uint _layer;

                    void main() {
                        vec2 transformed_pos = pos * scale + offset;
                        gl_Position = proj * view * vec4(transformed_pos, 0.0, 1.0);
                        _uv = uv;
                        _layer = layer;
                    }
                "#,
                r#"
                    #version 330

                    uniform sampler2DArray tex;

                    in vec2 _uv;
                    flat in uint _layer;

                    out vec4 frag_colour;

                    void main() {
                        frag_colour = texture(tex, vec3(_uv, _layer));
                    }
                "#,
            ),
        }
    }

    pub fn default(&self) -> &Shader<VertexPosColour, UniformProjView> {
        &self.default_shader
    }

    pub fn colour(&self) -> &ShaderInstanced<VertexPos, InstanceQuadColour, UniformProjView> {
        &self.colour_shader
    }

    pub fn texture(&self) -> &ShaderInstanced<VertexPosUv, InstanceQuadUv, UniformProjViewSampler<'static>> {
        &self.texture_shader
    }
}

pub struct Shader<V: Vertex, U: AsUniform> {
    pub(in crate::gl) program: Program,
    _phantom_v: PhantomData<V>,
    _phantom_u: PhantomData<U>,
}

pub struct ShaderInstanced<V: Vertex, I: Vertex, U: AsUniform> {
    pub(in crate::gl) program: Program,
    _phantom_v: PhantomData<V>,
    _phantom_i: PhantomData<I>,
    _phantom_u: PhantomData<U>,
}

impl<V: Vertex, U: AsUniform> Shader<V, U> {
    pub fn new(display: &Display<WindowSurface>, vs: &'static str, fs: &'static str) -> Self {
        Self {
            program: Program::from_source(display, vs, fs, None).unwrap(),
            _phantom_v: PhantomData,
            _phantom_u: PhantomData,
        }
    }
}

impl<V: Vertex, I: Vertex, U: AsUniform> ShaderInstanced<V, I, U> {
    pub fn new(display: &Display<WindowSurface>, vs: &'static str, fs: &'static str) -> Self {
        Self {
            program: Program::from_source(display, vs, fs, None).unwrap(),
            _phantom_v: PhantomData,
            _phantom_i: PhantomData,
            _phantom_u: PhantomData,
        }
    }
}

pub trait AsUniform: PartialEq {
    type Output: Uniforms;

    fn as_uniform(&self) -> Self::Output;
}

pub type Uniform<U, R> = UniformsStorage<'static, U, R>;

///Uniform Proj View

#[derive(PartialEq)]
pub struct UniformProjView(mat4!(f32), mat4!(f32));

impl UniformProjView {
    pub fn new(proj: mat4!(impl f32), view: mat4!(impl f32)) -> Self {
        Self(proj.into(), view.into())
    }
}

impl AsUniform for UniformProjView {
    type Output = Uniform<mat4!(f32), Uniform<mat4!(f32), EmptyUniforms>>;

    fn as_uniform(&self) -> Self::Output {
        uniform! {
            proj: self.0,
            view: self.1,
        }
    }
}

///Uniform Proj View Sampler

pub struct UniformProjViewSampler<'sampler>(mat4!(f32), mat4!(f32), Sampler<'sampler, Texture2dArray>);

impl<'sampler> UniformProjViewSampler<'sampler> {
    pub fn new(proj: mat4!(impl f32), view: mat4!(impl f32), sampler: Sampler<'sampler, Texture2dArray>) -> Self {
        Self(proj.into(), view.into(), sampler)
    }
}

impl<'sampler> AsUniform for UniformProjViewSampler<'sampler> {
    type Output = Uniform<Sampler<'sampler, Texture2dArray>, Uniform<mat4!(f32), Uniform<mat4!(f32), EmptyUniforms>>>;

    fn as_uniform(&self) -> Self::Output {
        uniform! {
            proj: self.0,
            view: self.1,
            tex: self.2,
        }
    }
}

impl PartialEq for UniformProjViewSampler<'_> {
    fn eq(&self, other: &Self) -> bool {
        self.0 == other.0 && self.1 == other.1 && self.2.0.get_id() == other.2.0.get_id() && self.2.1 == other.2.1
    }
}