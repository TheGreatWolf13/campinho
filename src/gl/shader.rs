use crate::gl::vertex_buffer::{InstanceLine, VertexPosColour};
use crate::impl_uniforms;
use glium::glutin::surface::WindowSurface;
use glium::uniforms::{EmptyUniforms, Uniforms, UniformsStorage};
use glium::{uniform, Display, Program, Vertex};
use std::marker::PhantomData;

pub struct ShaderManager {
    line_shader: ShaderInstanced<VertexPosColour, InstanceLine, UniformProjView>,
    default_shader: Shader<VertexPosColour, UniformProjView>,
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

                    in vec3 pos;
                    in vec4 colour;
                    in vec2 scale;
                    in vec2 offset;

                    out vec4 v2f_colour;

                    void main() {
                        vec3 transformed_pos = pos * vec3(scale, 1.0) + vec3(offset, 1.0);
                        gl_Position = proj * view * vec4(transformed_pos, 1.0);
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

                    in vec3 pos;
                    in vec4 colour;

                    out vec4 v2f_colour;

                    void main() {
                        gl_Position = proj * view * vec4(pos, 1.0);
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
        }
    }

    pub fn default(&self) -> &Shader<VertexPosColour, UniformProjView> {
        &self.default_shader
    }

    pub fn line(&self) -> &ShaderInstanced<VertexPosColour, InstanceLine, UniformProjView> {
        &self.line_shader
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

pub struct UniformProjView(Uniform<[[f32; 4]; 4], Uniform<[[f32; 4]; 4], EmptyUniforms>>);

impl UniformProjView {
    pub fn new(proj: impl Into<[[f32; 4]; 4]>, view: impl Into<[[f32; 4]; 4]>) -> Self {
        Self(uniform! {
            proj: proj.into(),
            view: view.into(),
        })
    }
}

impl_uniforms!(UniformProjView);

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