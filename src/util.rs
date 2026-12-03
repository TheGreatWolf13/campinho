use cgmath::{Point2, Vector2};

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

    pub fn contains(&self, point: impl Into<Point2<f32>>) -> bool {
        let point = point.into();
        point.x >= self.min().x && point.y >= self.min().y && point.x <= self.max().x && point.y <= self.max().y
    }
}