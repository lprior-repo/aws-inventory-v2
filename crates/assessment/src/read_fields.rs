macro_rules! read_fields {
    ($($mode:ident $field:ident: $ty:ty;)+) => {
        $(read_fields!(@$mode $field: $ty);)+
    };
    (@value $field:ident: $ty:ty) => { pub fn $field(&self) -> $ty { self.$field } };
    (@borrow $field:ident: $ty:ty) => { pub fn $field(&self) -> $ty { &self.$field } };
    (@take $field:ident: $ty:ty) => { pub fn $field(self) -> $ty { self.$field } };
    (@const_value $field:ident: $ty:ty) => { pub const fn $field(&self) -> $ty { self.$field } };
    (@const_borrow $field:ident: $ty:ty) => { pub const fn $field(&self) -> $ty { &self.$field } };
    (@const_take $field:ident: $ty:ty) => { pub const fn $field(self) -> $ty { self.$field } };
}
