use crate::extras::map::s::{SmExtra, StaticMap};

pub struct StaticItem0;

impl<T: IntoIterator> StaticMap<T> for StaticItem0 {
    type Mapped = Option<T::Item>;

    fn static_map(x: T) -> Self::Mapped {
        x.into_iter().next()
    }
}

pub type Item0 = SmExtra<StaticItem0>;
