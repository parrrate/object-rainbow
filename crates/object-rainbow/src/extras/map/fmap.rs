use crate::extras::map::s::{SmExtra, StaticMap};

mod private {
    use ghost::phantom;

    #[phantom]
    pub struct StaticFMap<M>;
}
#[doc(hidden)]
pub use self::private::*;

pub type StaticFMap<M> = private::StaticFMap<M>;

impl<T, I: IntoIterator<Item = T>, M: StaticMap<T>> StaticMap<I> for StaticFMap<M> {
    type Mapped = Vec<M::Mapped>;

    fn static_map(it: I) -> Self::Mapped {
        it.into_iter().map(M::static_map).collect()
    }
}

pub type FMap<M> = SmExtra<StaticFMap<M>>;
