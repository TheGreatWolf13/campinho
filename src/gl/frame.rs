use crate::colour::Colour;
use crate::font::GlyphVertex;
use crate::font::InstanceGlyph;
use crate::gl::shader::{AsUniform, Shader, ShaderInstanced};
use crate::gl::vertex_buffer::InstanceQuadUv;
use crate::gl::vertex_buffer::VertexPos;
use crate::gl::vertex_buffer::VertexPosUv;
use crate::gl::vertex_buffer::{BufferMark, InstanceQuadColour};
use crate::gl::vertex_buffer::{VertexBuffer, WritableVertexBuffer};
use crate::seq_literal;
use crate::VertexPosColour;
use glium::glutin::surface::WindowSurface;
use glium::index::IndicesSource;
use glium::vertex::VertexBufferSlice;
use glium::{Display, DrawParameters, Surface, Vertex};
use std::mem::ManuallyDrop;

pub struct FrameEngine {
    display: Display<WindowSurface>,
    buffer_holder: BufferHolder,
}

impl FrameEngine {
    pub fn new(display: Display<WindowSurface>) -> Self {
        Self {
            buffer_holder: BufferHolder::new(&display),
            display,
        }
    }

    pub fn start_frame(&'_ mut self) -> Frame<'_, '_> {
        Frame {
            display: &self.display,
            frame: ManuallyDrop::new(self.display.draw()),
            buffer_holder: &mut self.buffer_holder,
            draw_calls: 0,
        }
    }
}

pub struct Frame<'display, 'buffer> {
    display: &'display Display<WindowSurface>,
    frame: ManuallyDrop<glium::Frame>,
    buffer_holder: &'buffer mut BufferHolder,
    draw_calls: u32,
}

impl<'display, 'buffer> Frame<'display, 'buffer> {
    pub fn clear_colour(&mut self, colour: impl Colour::Trait) {
        self.frame.clear_color_srgb(colour.r(), colour.g(), colour.b(), colour.a());
    }

    #[allow(private_bounds)]
    pub fn draw<'a, V: Vertex, U: AsUniform>(&mut self, shader: &Shader<V, U>, vertex_buffer: BufferMark<V>, index_buffer: impl Into<IndicesSource<'a>>, uniforms: &U, draw_parameters: &DrawParameters<'_>)
    where
        BufferHolder: GetBuffer<V>,
    {
        drop(vertex_buffer);
        self.frame.draw(self.buffer_holder.get_buffer().slice(), index_buffer, &shader.program, &uniforms.as_uniform(), draw_parameters).unwrap();
        self.draw_calls += 1;
    }

    #[allow(private_bounds)]
    pub fn draw_indexed<'a, V: Vertex, I: Vertex, U: AsUniform>(&mut self, shader: &ShaderInstanced<V, I, U>, buffers: (BufferMark<V>, BufferMark<I>), index_buffer: impl Into<IndicesSource<'a>>, uniforms: &U, draw_parameters: &DrawParameters<'_>)
    where
        BufferHolder: GetBuffer<V>,
        BufferHolder: GetBuffer<I>,
    {
        drop(buffers);
        let vertex_buffer: VertexBufferSlice<'_, V> = self.buffer_holder.get_buffer().slice();
        let instance_buffer: VertexBufferSlice<'_, I> = self.buffer_holder.get_buffer().slice();
        self.frame.draw((vertex_buffer, instance_buffer.per_instance().unwrap()), index_buffer, &shader.program, &uniforms.as_uniform(), draw_parameters).unwrap();
        self.draw_calls += 1;
    }

    pub fn display(&self) -> &'display Display<WindowSurface> {
        &self.display
    }

    pub fn draw_calls(&self) -> u32 {
        self.draw_calls
    }

    pub fn setup_colour_vertex_buffer(&mut self) -> BufferMark<VertexPos> {
        let mut buffer = self.vertex_pos_buffer();
        let mut stack = buffer.stack();
        stack.push_many([
            VertexPos::new((0.0, 0.0)),
            VertexPos::new((1.0, 0.0)),
            VertexPos::new((0.0, 1.0)),
            VertexPos::new((1.0, 1.0)),
        ]);
        stack.finish()
    }

    pub fn setup_texture_vertex_buffer(&mut self) -> BufferMark<VertexPosUv> {
        let mut buffer = self.vertex_pos_uv_buffer();
        let mut stack = buffer.stack();
        stack.push_many([
            VertexPosUv::new((0.0, 0.0), (0.0, 1.0)),
            VertexPosUv::new((1.0, 0.0), (1.0, 1.0)),
            VertexPosUv::new((0.0, 1.0), (0.0, 0.0)),
            VertexPosUv::new((1.0, 1.0), (1.0, 0.0)),
        ]);
        stack.finish()
    }
}

impl<'display, 'buffer> Drop for Frame<'display, 'buffer> {
    fn drop(&mut self) {
        //SAFETY: this ManuallyDrop will not be used again, as the value is dropped
        unsafe {
            ManuallyDrop::take(&mut self.frame).finish().unwrap();
        }
    }
}

trait GetBuffer<V: Vertex> {
    fn get_buffer(&self) -> &VertexBuffer<V>;
}

seq_literal!(N in ("VertexPos", "VertexPosColour", "VertexPosUv", "GlyphVertex", "InstanceQuadColour", "InstanceQuadUv", "InstanceGlyph") {
    struct BufferHolder {
        #(
            [<N:snake>]: VertexBuffer<[<N>]>,
        )*
    }

    impl BufferHolder {
        fn new(display: &Display<WindowSurface>) -> Self {
            Self {
                #(
                    [<N:snake>]: VertexBuffer::new(stringify!([<N>]), display, 64),
                )*
            }
        }
    }

    #(
        impl GetBuffer<[<N>]> for BufferHolder {
            fn get_buffer(&self) -> &VertexBuffer<[<N>]> {
                &self.[<N:snake>]
            }
        }
    )*

    impl <'display, 'buffer> Frame<'display, 'buffer> {
        #(
            pub fn [<N:snake _buffer>](&'_ mut self) -> WritableVertexBuffer<'_, 'display, [<N>]> {
                self.buffer_holder.[<N:snake>].write(&self.display)
            }
        )*
    }
});
