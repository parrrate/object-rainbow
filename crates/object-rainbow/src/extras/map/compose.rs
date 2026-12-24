use crate::extras::map::s::{SmExtra, StaticMap};

mod private {
    use ghost::phantom;

    #[phantom]
    pub struct StaticCompose<A, B>;
}
#[doc(hidden)]
pub use self::private::*;

pub type StaticCompose<A, B> = private::StaticCompose<A, B>;

impl<T, A: StaticMap<T>, B: StaticMap<A::Mapped>> StaticMap<T> for StaticCompose<A, B> {
    type Mapped = B::Mapped;

    fn static_map(x: T) -> Self::Mapped {
        B::static_map(A::static_map(x))
    }
}

pub type Compose<A, B> = SmExtra<StaticCompose<A, B>>;
