use crate::extras::map::s::{SmExtra, StaticMap};

pub struct StaticSwap;

impl<A, B> StaticMap<(A, B)> for StaticSwap {
    type Mapped = (B, A);

    fn static_map((a, b): (A, B)) -> Self::Mapped {
        (b, a)
    }
}

pub type Swap = SmExtra<StaticSwap>;
