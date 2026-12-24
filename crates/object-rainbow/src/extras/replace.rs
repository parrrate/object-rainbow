use crate::*;

use super::map::Map;

#[pod]
pub struct ReplaceExtra<Extra = ()>(pub Extra);

impl<E: 'static + Clone, X: 'static + Clone> Map<X> for ReplaceExtra<E> {
    type Mapped = E;

    fn map(&self, _: X) -> Self::Mapped {
        self.0.clone()
    }
}
