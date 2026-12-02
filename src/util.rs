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