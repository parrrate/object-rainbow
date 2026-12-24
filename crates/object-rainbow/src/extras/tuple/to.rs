use crate::extras::map::s::{SmExtra, StaticMap};

pub struct StaticToTuple0;

impl<T> StaticMap<T> for StaticToTuple0 {
    type Mapped = ();

    fn static_map(_: T) -> Self::Mapped {}
}

pub type ToTuple0 = SmExtra<StaticToTuple0>;

pub struct StaticToTuple2;

impl<T: Clone> StaticMap<T> for StaticToTuple2 {
    type Mapped = (T, T);

    fn static_map(x: T) -> Self::Mapped {
        (x.clone(), x)
    }
}

pub type ToTuple2 = SmExtra<StaticToTuple2>;
