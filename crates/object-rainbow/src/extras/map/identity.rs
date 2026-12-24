use crate::extras::map::s::{SmExtra, StaticMap};

pub struct StaticIdentity;

impl<T> StaticMap<T> for StaticIdentity {
    type Mapped = T;

    fn static_map(x: T) -> Self::Mapped {
        x
    }
}

pub type Identity = SmExtra<StaticIdentity>;
