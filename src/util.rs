use cgmath::num_traits::Pow;
use cgmath::{point2, Point2, Vector2};
use log::warn;
use std::fmt::Display;

#[macro_export]
macro_rules! if_else {
    ($condition:expr => $if_true:expr ; $if_false:expr) => {
        if $condition {
            $if_true
        } //
        else {
            $if_false
        }
    };
}

#[macro_export]
macro_rules! seq_literal {
    ($n: ident in ($($l:literal),+) $b:tt) => {
        super_seq_macro::seq!($n in (0..[$($l),+].len()).collect().map(|i| [$($l),+][i]) {
            paste::paste! $b
        });
    };
}

#[macro_export]
macro_rules! make_bitfield {
    ($ty:tt in $parent:tt => $name:ident) => {
        impl std::ops::Deref for $parent {
            type Target = $ty;

            fn deref(&self) -> &Self::Target {
                &self.$name
            }
        }

        impl std::ops::DerefMut for $parent {
            fn deref_mut(&mut self) -> &mut Self::Target {
                &mut self.$name
            }
        }
    }
}

#[derive(Copy, Clone)]
pub struct Rect {
    pos: Point2<f32>,
    size: Vector2<f32>,
}

impl Rect {
    pub fn new(pos: impl Into<Point2<f32>>, size: impl Into<Vector2<f32>>) -> Self {
        Self {
            pos: pos.into(),
            size: size.into(),
        }
    }

    pub fn min(&self) -> Point2<f32> {
        self.pos
    }

    pub fn max(&self) -> Point2<f32> {
        self.pos + self.size
    }

    pub fn pos(&self) -> Point2<f32> {
        self.pos
    }

    pub fn set_pos(&mut self, pos: impl Into<Point2<f32>>) {
        self.pos = pos.into();
    }

    pub fn size(&self) -> Vector2<f32> {
        self.size
    }

    pub fn min_max(&self) -> Point2<f32> {
        point2(self.min().x, self.max().y)
    }

    pub fn max_min(&self) -> Point2<f32> {
        point2(self.max().x, self.min().y)
    }

    pub fn width(&self) -> f32 {
        self.size.x
    }

    pub fn height(&self) -> f32 {
        self.size.y
    }

    pub fn contains(&self, point: impl Into<Point2<f32>>) -> bool {
        let point = point.into();
        point.x >= self.min().x && point.y >= self.min().y && point.x <= self.max().x && point.y <= self.max().y
    }
}

pub trait Lerp {
    fn ease_out_quart(self) -> Self;
}

impl Lerp for f32 {
    fn ease_out_quart(self) -> Self {
        1.0f32 - (1.0 - self).pow(4)
    }
}

mod sealed {
    pub trait Sealed {}
}

pub trait ResultThrow<T, E>: sealed::Sealed {
    fn throw_ok(self, message: &'static str) -> Option<T>;
}

impl<T, E: Display> sealed::Sealed for Result<T, E> {}

impl<T, E: Display> ResultThrow<T, E> for Result<T, E> {
    fn throw_ok(self, message: &'static str) -> Option<T> {
        match self {
            Ok(ok) => Some(ok),
            Err(e) => {
                warn!("{}: {}", message, e);
                None
            }
        }
    }
}

pub trait OptionThrow<T>: sealed::Sealed {
    fn throw(self, message: &'static str) -> Option<T>;
}

impl<T> sealed::Sealed for Option<T> {}

impl<T> OptionThrow<T> for Option<T> {
    fn throw(self, message: &'static str) -> Option<T> {
        match self {
            None => {
                warn!("{}", message);
                None
            }
            Some(t) => Some(t)
        }
    }
}