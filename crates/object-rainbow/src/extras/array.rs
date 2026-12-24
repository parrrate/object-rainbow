use crate::{runtime_array::RuntimeArray, *};

use super::{Extras, map_extra::MappedExtra, tuple::item::Extra1};

#[derive(
    Debug, ToOutput, InlineOutput, ListHashes, Topological, Parse, ParseInline, PartialEq, Clone,
)]
pub struct ExtraArray<T, E> {
    pub extra: MappedExtra<Extras<E>, Extra1>,
    pub items: RuntimeArray<T>,
}

impl<T, E> CanonicalExtra for ExtraArray<T, E> {
    type Extra = (u64, E);
}

impl<T, E: Clone> ToCanonicalExtra for ExtraArray<T, E> {
    fn canonical_extra(&self) -> Self::Extra {
        (self.items.len() as _, self.extra.1.0.clone())
    }
}
