use crate::*;

pub mod array;
pub mod fetch_extra;
pub mod inline;
pub mod map;
pub mod mapped;
pub mod none_terminated;
pub mod option;
pub mod parse;
pub mod replace;
pub mod tuple;
pub mod with_inline;

#[derive(Debug, Clone, Copy, ParseAsInline, PartialEq, Eq, PartialOrd, Ord, Default, Hash)]
/// Only participates in [`ParseInline`] (and [`CanonicalExtra`]), by extracting the extra context.
pub struct Extras<Extra>(pub Extra);

impl<Extra> Deref for Extras<Extra> {
    type Target = Extra;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl<Extra> ToOutput for Extras<Extra> {
    fn to_output(&self, _: &mut (impl ?Sized + Output)) {}
}

impl<Extra> InlineOutput for Extras<Extra> {}

impl<I: PointInput> ParseInline<I> for Extras<I::Extra> {
    fn parse_inline(input: &mut I) -> object_rainbow::Result<Self> {
        Ok(Self(input.extra().clone()))
    }
}

impl<Extra> ListHashes for Extras<Extra> {}
impl<Extra> Topological for Extras<Extra> {}

impl<Extra> CanonicalExtra for Extras<Extra> {
    type Extra = Extra;
}

impl<Extra: Clone> ToCanonicalExtra for Extras<Extra> {
    fn canonical_extra(&self) -> Self::Extra {
        self.0.clone()
    }
}

impl<Extra> Size for Extras<Extra> {
    type Size = typenum::U0;
    const SIZE: usize = 0;
}

impl<Extra> MaybeHasNiche for Extras<Extra> {
    type MnArray = NoNiche<ZeroNoNiche<<Self as Size>::Size>>;
}
