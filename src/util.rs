use cgmath::num_traits::Pow;
use cgmath::{point2, Point2, Vector2};
use easy_ext::ext;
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
macro_rules! impl_deref {
    (<($($gen_decl:tt)+)> $ty:ident <($($ty_args:tt)*)> in $parent:ident <($($parent_args:tt)*)> => $name:ident) => {
        impl <$($gen_decl)+> std::ops::Deref for $parent <$($parent_args)*> {
            type Target = $ty <$($ty_args)*>;

            fn deref(&self) -> &Self::Target {
                &self.$name
            }
        }

        impl <$($gen_decl)+> std::ops::DerefMut for $parent <$($parent_args)*> {
            fn deref_mut(&mut self) -> &mut Self::Target {
                &mut self.$name
            }
        }
    };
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

impl<T, E: Display> sealed::Sealed for Result<T, E> {}

#[ext(ResultExt)]
pub impl<T, E: Display> Result<T, E> {
    fn throw_ok(self, message: &'static str) -> Option<T>
    where
        Self: sealed::Sealed,
    {
        match self {
            Ok(ok) => Some(ok),
            Err(e) => {
                warn!("{}: {}", message, e);
                None
            }
        }
    }
}

impl<T> sealed::Sealed for Option<T> {}

#[ext(OptionExt)]
pub impl<T> Option<T> {
    fn throw(self, message: &'static str) -> Option<T>
    where
        Self: sealed::Sealed,
    {
        match self {
            None => {
                warn!("{}", message);
                None
            }
            Some(t) => Some(t)
        }
    }
}

#[macro_export]
macro_rules! vec2 {
    (impl $ty:ty) => {
        impl Into<[$ty; 2]>
    };
    ($ty:ty) => {
        [$ty; 2]
    };
}

#[macro_export]
macro_rules! vec3 {
    (impl $ty:ty) => {
        impl Into<[$ty; 3]>
    };
    ($ty:ty) => {
        [$ty; 3]
    }
}

#[macro_export]
macro_rules! vec4 {
    (impl $ty:ty) => {
        impl Into<[$ty; 4]>
    };
    ($ty:ty) => {
        [$ty; 4]
    };
}

#[macro_export]
macro_rules! mat4 {
    (impl $ty:ty) => {
        impl Into<[[$ty; 4]; 4]>
    };
    ($ty:ty) => {
        [[$ty; 4]; 4]
    };
}

#[macro_export]
macro_rules! seq_paste {
    ($n: ident in ($($l:literal),+) $b:tt) => {
        crate::seq_literal!($n in ($($l),+) {
            paste::paste! $b
        });
    };
}

pub struct RingIterator {
    radius: u32,
    step: u32,
}

impl RingIterator {
    pub fn new(radius: u32) -> Self {
        RingIterator {
            radius,
            step: 0,
        }
    }
}

impl Iterator for RingIterator {
    type Item = (i32, i32);

    fn next(&mut self) -> Option<Self::Item> {
        let ring_size = 8 * self.radius;
        if self.step >= ring_size {
            return None;
        }
        let r = self.radius as i32;
        let s = self.step as i32;
        let side = 2 * r;
        let (dx, dy) = if s < side {
            (-r + s, -r)
        } //
        else if s < 2 * side {
            (r, -r + s - side)
        } //
        else if s < 3 * side {
            (r - (s - 2 * side), r)
        } //
        else {
            (-r, r - (s - 3 * side))
        };
        self.step += 1;
        Some((dx, dy))
    }
}