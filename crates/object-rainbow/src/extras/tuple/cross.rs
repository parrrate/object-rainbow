use crate::extras::map::s::{SmExtra, StaticMap};

pub struct StaticOneCrossN;

impl<A: Clone, B, T: IntoIterator<Item = B>> StaticMap<(A, T)> for StaticOneCrossN {
    type Mapped = Vec<(A, B)>;

    fn static_map((a, b): (A, T)) -> Self::Mapped {
        b.into_iter().map(|b| (a.clone(), b)).collect()
    }
}

pub type OneCrossN = SmExtra<StaticOneCrossN>;
