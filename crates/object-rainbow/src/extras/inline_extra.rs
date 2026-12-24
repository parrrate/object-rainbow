use crate::{map_extra::Map, *};

/// Parses `Extra`, then provides it to `T`'s parser.
#[pod]
pub struct InlineExtra<Extra = ()>(pub Extra);

impl<E: 'static + Clone, X: 'static + Clone> Map<X> for InlineExtra<E> {
    type Mapped = (E, X);

    fn map(&self, extra: X) -> Self::Mapped {
        (self.0.clone(), extra)
    }
}

#[pod]
pub struct ReplaceExtra<Extra = ()>(pub Extra);

impl<E: 'static + Clone, X: 'static + Clone> Map<X> for ReplaceExtra<E> {
    type Mapped = E;

    fn map(&self, _: X) -> Self::Mapped {
        self.0.clone()
    }
}
