use crate::extras::map::s::{SmExtra, StaticMap};

mod private {
    use ghost::phantom;

    #[phantom]
    pub struct StaticMap1<M>;
}
#[doc(hidden)]
pub use self::private::*;

pub type StaticMap1<M> = private::StaticMap1<M>;

impl<A, B, M: StaticMap<B>> StaticMap<(A, B)> for StaticMap1<M> {
    type Mapped = (A, M::Mapped);

    fn static_map((a, b): (A, B)) -> Self::Mapped {
        (a, M::static_map(b))
    }
}

pub type Map1<M> = SmExtra<StaticMap1<M>>;
