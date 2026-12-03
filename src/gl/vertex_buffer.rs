use crate::colour::Colour;
use cgmath::{Point2, Vector2, Vector3};
use glium::buffer::WriteMapping;
use glium::glutin::surface::WindowSurface;
use glium::vertex::{VertexBuffer as VB, VertexBufferSlice};
use glium::{implement_vertex, Display, Vertex};
use log::debug;
use seq_macro::seq;
use std::marker::PhantomData;
use std::mem;

const BARYCENTER_BASIS: [[f32; 2]; 3] = [
    [0.0, 0.0],
    [1.0, 0.0],
    [0.0, 1.0],
];
const TRIANGLE_BORDER_ORDER: [u32; 3] = {
    let mut arr = [2, 0, 1];
    arr.reverse();
    arr
};

#[derive(Copy, Clone)]
pub struct VertexPosColour {
    pub pos: [f32; 3],
    pub colour: [f32; 4],
}

impl VertexPosColour {
    pub fn new(pos: impl Into<Point2<f32>>, color: impl Colour) -> Self {
        let pos = pos.into();
        Self {
            pos: [pos.x, pos.y, 0.0],
            colour: [color.r(), color.g(), color.b(), color.a()],
        }
    }
}

#[derive(Copy, Clone)]
pub struct VertexPos {
    pub pos: [f32; 3],
}

impl VertexPos {
    pub fn new(x: f32, y: f32) -> Self {
        Self {
            pos: [x, y, 0.0],
        }
    }
}

#[derive(Copy, Clone)]
pub struct VertexBorder {
    pub pos: [f32; 3],
    pub fill_colour: [f32; 4],
    pub border_colour: [f32; 4],
    pub barycenter_basis: [f32; 2],
    pub borders: [f32; 3],
}

#[derive(Copy, Clone)]
pub struct InstanceLine {
    pub scale: [f32; 2],
    pub offset: [f32; 2],
    pub colour: [f32; 4],
}

pub enum LineLength {
    X(f32),
    Y(f32),
}

impl InstanceLine {
    pub fn new(scale: impl Into<Point2<f32>>, offset: impl Into<Point2<f32>>, colour: impl Colour) -> Self {
        let scale = scale.into();
        let offset = offset.into();
        Self {
            scale: [scale.x, scale.y],
            offset: [offset.x, offset.y],
            colour: colour.as_array(),
        }
    }

    pub fn line(length: LineLength, thickness: f32, offset: impl Into<Point2<f32>>, colour: impl Colour) -> Self {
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

implement_vertex!(VertexPos, pos);
implement_vertex!(VertexPosColour, pos, colour);
implement_vertex!(VertexBorder, pos, fill_colour, border_colour, barycenter_basis, borders);
implement_vertex!(InstanceLine, scale, offset, colour);

seq!(N in 0b000..=0b111 {
    #[derive(Copy, Clone, PartialEq, Eq, Debug)]
    #[repr(u8)]
    pub enum BitSet3 {
        #(
            B~N = N,
        )*
    }
});

impl BitSet3 {
    pub const fn test(self, vertex: u32) -> bool {
        ((self as u8 >> vertex) & 1) == 1
    }

    pub fn as_array(self) -> [f32; 3] {
        let mut array = [0.0; 3];
        for (i, vertex) in TRIANGLE_BORDER_ORDER.iter().enumerate() {
            if !self.test(*vertex) {
                array[i] = f32::INFINITY;
            }
        }
        array
    }
}

seq!(N in 0b0001..=0b1111 {
    #[derive(Copy, Clone)]
    #[repr(u8)]
    pub enum BitSet4 {
        #(
            B~N = N,
        )*
    }
});

impl BitSet4 {
    pub const fn test(self, vertex: u32) -> bool {
        ((self as u8 >> vertex) & 1) == 1
    }

    pub fn nth_triangle(self, triangle: usize) -> BitSet3 {
        match triangle {
            0 => {
                let bit_pattern = (self as u8 >> 1) & 0b110;
                unsafe {
                    mem::transmute(bit_pattern)
                }
            }
            1 => {
                let bit_pattern = self as u8 & 0b011;
                unsafe {
                    mem::transmute(bit_pattern)
                }
            }
            _ => unreachable!(),
        }
    }
}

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

impl<'a, 'b, T: Vertex> WritableVertexBuffer<'a, 'b, T> {
    pub fn stack(&mut self) -> WritableVertexBufferStack<'_, T> {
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

    pub fn finish(self) -> BufferMark<T> {
        BufferMark {
            _phantom: PhantomData,
        }
    }
}

impl<'a> WritableVertexBufferStack<'a, VertexBorder> {
    pub fn push_bordered_triangle(&mut self, vertices: [[f32; 3]; 3], fill_colour: impl Colour, border_colour: impl Colour, borders: BitSet3) {
        let (borders, border_colour) = if borders == BitSet3::B000 {
            (BitSet3::B111, fill_colour.as_array())
        } //
        else {
            (borders, border_colour.as_array())
        };
        for (i, basis) in BARYCENTER_BASIS.iter().enumerate() {
            self.push(VertexBorder {
                pos: vertices[i],
                fill_colour: fill_colour.as_array(),
                border_colour,
                barycenter_basis: *basis,
                borders: borders.as_array(),
            })
        }
    }

    pub fn push_bordered_quad(&mut self, vertices: [[f32; 3]; 4], fill_colour: impl Colour, border_colour: impl Colour, borders: BitSet4) {
        //Make two triangles: [0, 1, 2] and [0, 2, 3]
        let tringle_vertices = [
            [0, 1, 2],
            [0, 2, 3],
        ].map(|i| i.map(|i| vertices[i]));
        for (i, triangle) in tringle_vertices.iter().enumerate().rev() {
            self.push_bordered_triangle(*triangle, fill_colour, border_colour, borders.nth_triangle(i));
            break;
        }
    }
}