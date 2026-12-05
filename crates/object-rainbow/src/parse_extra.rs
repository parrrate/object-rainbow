use crate::*;

#[derive(Debug, ListHashes, Topological, Clone, Copy, Default, ParseAsInline)]
/// [Parse]s the object from bytes extra.
pub struct ParseExtra<T>(pub T);

impl<T: ToOutput> ToOutput for ParseExtra<T> {
    fn to_output(&self, output: &mut (impl ?Sized + Output)) {
        if output.is_mangling() {
            self.0.to_output(output);
        }
    }
}

impl<T: ToOutput> InlineOutput for ParseExtra<T> {}

impl<
    T: ParseSliceExtra<B>,
    I: PointInput<Extra = (A, B)>,
    A: 'static + Clone + AsRef<[u8]>,
    B: 'static + Clone,
> ParseInline<I> for ParseExtra<T>
{
    fn parse_inline(input: &mut I) -> crate::Result<Self> {
        T::parse_slice_extra(
            input.extra().0.as_ref(),
            &input.resolve(),
            &input.extra().1.clone(),
        )
        .map(Self)
    }
}
