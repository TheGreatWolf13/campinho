use crate::colour::Colour;
use crate::{vec2, vec4};
use cgmath::{Point2, Vector2};
use glium::buffer::WriteMapping;
use glium::glutin::surface::WindowSurface;
use glium::vertex::{VertexBuffer as VB, VertexBufferSlice};
use glium::{implement_vertex, Display, Vertex};
use log::debug;
use std::marker::PhantomData;

///Vertex Pos

#[derive(Copy, Clone)]
pub struct VertexPos {
    pub pos: vec2!(f32),
}

impl VertexPos {
    pub fn new(pos: impl Into<Point2<f32>>) -> Self {
        let pos = pos.into();
        Self {
            pos: [pos.x, pos.y],
        }
    }
}

///Vertex Pos Colour

#[derive(Copy, Clone)]
pub struct VertexPosColour {
    pub pos: vec2!(f32),
    pub colour: vec4!(f32),
}

impl VertexPosColour {
    pub fn new(pos: impl Into<Point2<f32>>, color: impl Colour::Trait) -> Self {
        let pos = pos.into();
        Self {
            pos: [pos.x, pos.y],
            colour: [color.r(), color.g(), color.b(), color.a()],
        }
    }
}

///Vertex Pos UV

#[derive(Copy, Clone)]
pub struct VertexPosUv {
    pub pos: vec2!(f32),
    pub uv: vec2!(f32),
}

impl VertexPosUv {
    pub fn new(pos: impl Into<Point2<f32>>, uv: impl Into<Point2<f32>>) -> Self {
        let pos = pos.into();
        let uv = uv.into();
        Self {
            pos: [pos.x, pos.y],
            uv: [uv.x, uv.y],
        }
    }
}

///Instance Line

#[derive(Copy, Clone)]
pub struct InstanceQuadColour {
    pub scale: vec2!(f32),
    pub offset: vec2!(f32),
    pub colour: vec4!(f32),
}

pub enum LineLength {
    X(f32),
    Y(f32),
}

impl InstanceQuadColour {
    pub fn new(scale: impl Into<Vector2<f32>>, offset: impl Into<Point2<f32>>, colour: impl Colour::Trait) -> Self {
        let scale = scale.into();
        let offset = offset.into();
        Self {
            scale: [scale.x, scale.y],
            offset: [offset.x, offset.y],
            colour: colour.as_array(),
        }
    }

    pub fn line(length: LineLength, thickness: f32, offset: impl Into<Point2<f32>>, colour: impl Colour::Trait) -> Self {
        let mut offset = offset.into();
        offset.x -= thickness / 2.0;
        offset.y -= thickness / 2.0;
        let (scale_x, scale_y) = match length {
            LineLength::X(len) => {
                (len + thickness, thickness)
            }
            LineLength::Y(len) => {
                (thickness, len + thickness)
            }
        };
        Self {
            scale: [scale_x, scale_y],
            offset: [offset.x, offset.y],
            colour: colour.as_array(),
        }
    }
}

///Instance Quad UV

#[derive(Copy, Clone)]
pub struct InstanceQuadUv {
    scale: vec2!(f32),
    offset: vec2!(f32),
    layer: u32,
}

impl InstanceQuadUv {
    pub fn new(scale: impl Into<Vector2<f32>>, offset: impl Into<Point2<f32>>, layer: u32) -> Self {
        let scale = scale.into();
        let offset = offset.into();
        Self {
            scale: [scale.x, scale.y],
            offset: [offset.x, offset.y],
            layer,
        }
    }
}

implement_vertex!(VertexPos, pos);
implement_vertex!(VertexPosColour, pos, colour);
implement_vertex!(VertexPosUv, pos, uv);
implement_vertex!(InstanceQuadColour, scale, offset, colour);
implement_vertex!(InstanceQuadUv, scale, offset, layer);

pub struct BufferMark<T: Vertex> {
    _phantom: PhantomData<T>,
}

pub struct VertexBuffer<T: Vertex> {
    name: &'static str,
    inner: VB<T>,
    used: usize,
    overflow: Vec<T>,
}

pub struct WritableVertexBuffer<'buffer, 'display, T: Vertex> {
    inner: &'buffer mut VertexBuffer<T>,
    display: &'display Display<WindowSurface>,
}

pub struct WritableVertexBufferStack<'a, T: Vertex> {
    inner: WriteMapping<'a, [T]>,
    overflow: &'a mut Vec<T>,
    used: &'a mut usize,
}

impl<T: Vertex> VertexBuffer<T> {
    pub fn new(name: &'static str, display: &Display<WindowSurface>, capacity: usize) -> Self {
        Self {
            name,
            inner: VB::empty_dynamic(display, capacity).unwrap(),
            used: 0,
            overflow: Vec::new(),
        }
    }

    pub fn slice(&self) -> VertexBufferSlice<'_, T> {
        self.inner.slice(..self.used).unwrap()
    }

    pub fn write<'buffer, 'display>(&'buffer mut self, display: &'display Display<WindowSurface>) -> WritableVertexBuffer<'buffer, 'display, T> {
        WritableVertexBuffer {
            inner: self,
            display,
        }
    }

    pub fn len(&self) -> usize {
        self.inner.len()
    }
}

impl<'buffer, 'display, T: Vertex> WritableVertexBuffer<'buffer, 'display, T> {
    pub fn stack(&'_ mut self) -> WritableVertexBufferStack<'_, T> {
        self.inner.used = 0;
        WritableVertexBufferStack {
            inner: self.inner.inner.map_write(),
            used: &mut self.inner.used,
            overflow: &mut self.inner.overflow,
        }
    }
}

impl<'a, 'b, T: Vertex> Drop for WritableVertexBuffer<'a, 'b, T> {
    fn drop(&mut self) {
        if !self.inner.overflow.is_empty() {
            debug!("Reallocating {}: buffer from {} to {} vertices", self.inner.name, self.inner.inner.len(), self.inner.used.max(self.inner.inner.len() * 2));
            //Needs reallocation
            let mut new_buffer = VB::empty_dynamic(self.display, self.inner.used.max(self.inner.inner.len() * 2)).unwrap();
            self.inner.inner.copy_to(&new_buffer).unwrap();
            {
                let mut writing = new_buffer.map_write();
                for (i, index) in (self.inner.inner.len()..self.inner.used).enumerate() {
                    writing.set(index, self.inner.overflow[i]);
                }
                self.inner.overflow.clear();
            }
            self.inner.inner = new_buffer;
        }
    }
}

impl<'a, T: Vertex> WritableVertexBufferStack<'a, T> {
    pub fn push(&mut self, v: T) {
        if *self.used < self.inner.len() {
            self.inner.set(*self.used, v);
            *self.used += 1;
        } //
        else {
            self.overflow.push(v);
            *self.used += 1;
        }
    }

    pub fn push_many<const N: usize>(&mut self, v: [T; N]) {
        for t in v {
            self.push(t);
        }
    }

    pub fn push_slice(&mut self, v: &[T]) {
        for t in v {
            self.push(*t);
        }
    }

    pub fn finish(self) -> BufferMark<T> {
        BufferMark {
            _phantom: PhantomData,
        }
    }
}