use crate::*;

#[pod(no_copy, no_inline_output, no_parse, no_size, no_niche)]
#[derive(ParseAsInline)]
/// Array with its length encoded in the extra.
pub struct RuntimeArray<T>(pub Vec<T>);

impl<T> Deref for RuntimeArray<T> {
    type Target = Vec<T>;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl<T> DerefMut for RuntimeArray<T> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.0
    }
}

impl<A> FromIterator<A> for RuntimeArray<A> {
    fn from_iter<T: IntoIterator<Item = A>>(iter: T) -> Self {
        Self(iter.into_iter().collect())
    }
}

/// Here we assume extra will match on re-parsing, which is a general requirement for correctness
/// anyway.
impl<T: InlineOutput> InlineOutput for RuntimeArray<T> {}

impl<T: ParseInline<I::WithExtra<E>>, I: PointInput<Extra = (u64, E)>, E: 'static + Clone>
    ParseInline<I> for RuntimeArray<T>
{
    fn parse_inline(input: &mut I) -> crate::Result<Self> {
        let (n, extra) = input.extra().clone();
        input
            .with_inline_extra(extra, |input| {
                input.parse_vec_n(n.try_into().map_err(|_| Error::UnsupportedLength)?)
            })
            .map(Self)
    }
}
