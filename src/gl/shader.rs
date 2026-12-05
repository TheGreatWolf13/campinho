use crate::gl::vertex_buffer::{InstanceLine, InstanceQuadUv, VertexPos, VertexPosColour, VertexPosUv};
use crate::impl_uniforms;
use glium::glutin::surface::WindowSurface;
use glium::texture::Texture2dArray;
use glium::uniforms::{EmptyUniforms, Sampler, Uniforms, UniformsStorage};
use glium::{uniform, Display, Program, Vertex};
use std::marker::PhantomData;

pub struct ShaderManager {
    line_shader: ShaderInstanced<VertexPos, InstanceLine, UniformProjView>,
    default_shader: Shader<VertexPosColour, UniformProjView>,
    texture_shader: ShaderInstanced<VertexPosUv, InstanceQuadUv, UniformProjViewSampler<'static>>,
}

impl ShaderManager {
    pub fn new(display: &Display<WindowSurface>) -> Self {
        Self {
            line_shader: ShaderInstanced::new(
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

    pub fn line(&self) -> &ShaderInstanced<VertexPos, InstanceLine, UniformProjView> {
        &self.line_shader
    }

    pub fn texture(&self) -> &ShaderInstanced<VertexPosUv, InstanceQuadUv, UniformProjViewSampler<'static>> {
        &self.texture_shader
    }
}

pub struct Shader<V: Vertex, U: Uniforms> {
    pub(in crate::gl) program: Program,
    _phantom_v: PhantomData<V>,
    _phantom_u: PhantomData<U>,
}

pub struct ShaderInstanced<V: Vertex, I: Vertex, U: Uniforms> {
    pub(in crate::gl) program: Program,
    _phantom_v: PhantomData<V>,
    _phantom_i: PhantomData<I>,
    _phantom_u: PhantomData<U>,
}

impl<V: Vertex, U: Uniforms> Shader<V, U> {
    pub fn new(display: &Display<WindowSurface>, vs: &'static str, fs: &'static str) -> Self {
        Self {
            program: Program::from_source(display, vs, fs, None).unwrap(),
            _phantom_v: PhantomData,
            _phantom_u: PhantomData,
        }
    }
}

impl<V: Vertex, I: Vertex, U: Uniforms> ShaderInstanced<V, I, U> {
    pub fn new(display: &Display<WindowSurface>, vs: &'static str, fs: &'static str) -> Self {
        Self {
            program: Program::from_source(display, vs, fs, None).unwrap(),
            _phantom_v: PhantomData,
            _phantom_i: PhantomData,
            _phantom_u: PhantomData,
        }
    }
}

pub type Uniform<U, R> = UniformsStorage<'static, U, R>;

///Uniform Proj View

pub struct UniformProjView(Uniform<[[f32; 4]; 4], Uniform<[[f32; 4]; 4], EmptyUniforms>>);

impl UniformProjView {
    pub fn new(proj: impl Into<[[f32; 4]; 4]>, view: impl Into<[[f32; 4]; 4]>) -> Self {
        Self(uniform! {
            proj: proj.into(),
            view: view.into(),
        })
    }
}

///Uniform Proj View Sampler

pub struct UniformProjViewSampler<'sampler>(Uniform<Sampler<'sampler, Texture2dArray>, Uniform<[[f32; 4]; 4], Uniform<[[f32; 4]; 4], EmptyUniforms>>>);

impl<'sampler> UniformProjViewSampler<'sampler> {
    pub fn new(proj: impl Into<[[f32; 4]; 4]>, view: impl Into<[[f32; 4]; 4]>, sampler: Sampler<'sampler, Texture2dArray>) -> Self {
        Self(uniform! {
            proj: proj.into(),
            view: view.into(),
            tex: sampler,
        })
    }
}

impl_uniforms!(UniformProjView);
impl_uniforms!(UniformProjViewSampler<'_>);

#[macro_export]
macro_rules! impl_uniforms {
    ($name:ty) => {
        impl glium::uniforms::Uniforms for $name {
            fn visit_values<'a, F: FnMut(&str, glium::uniforms::UniformValue<'a>)>(&'a self, f: F) {
                self.0.visit_values(f)
            }
        }
    }
}