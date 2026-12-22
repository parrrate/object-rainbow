use std::ops::Mul;

use crate::{array_niche::ArrayNiche, *};

impl<T: InlineOutput, N: ArraySize> ToOutput for Array<T, N> {
    fn to_output(&self, output: &mut (impl ?Sized + Output)) {
        T::slice_to_output(self, output);
    }
}

impl<T: InlineOutput, N: ArraySize> InlineOutput for Array<T, N> {}

impl<T: ListHashes, N: ArraySize> ListHashes for Array<T, N> {
    fn list_hashes(&self, f: &mut (impl ?Sized + FnMut(Hash))) {
        self.iter_list_hashes(f);
    }
}

impl<T: Topological, N: ArraySize> Topological for Array<T, N> {
    fn traverse(&self, visitor: &mut (impl ?Sized + PointVisitor)) {
        self.iter_traverse(visitor);
    }
}

impl<T: Size, N: ArraySize> Size for Array<T, N>
where
    N: Mul<T::Size, Output: Unsigned>,
{
    type Size = <N as Mul<T::Size>>::Output;
}

impl<T: ParseInline<I>, N: ArraySize, I: ParseInput> Parse<I> for Array<T, N> {
    fn parse(input: I) -> crate::Result<Self> {
        Self::parse_as_inline(input)
    }
}

impl<T: ParseInline<I>, N: ArraySize, I: ParseInput> ParseInline<I> for Array<T, N> {
    fn parse_inline(input: &mut I) -> crate::Result<Self> {
        input.parse_hybrid_array()
    }
}

impl<T: ByteOrd + InlineOutput, N: ArraySize> ByteOrd for Array<T, N> {
    fn bytes_cmp(&self, other: &Self) -> Ordering {
        self.iter_bytes_cmp(other)
    }
}

impl<T, N: ArraySize, M> MaybeHasNiche for Array<T, N>
where
    ArrayNiche<T, N>: MaybeHasNiche<MnArray = M>,
{
    type MnArray = M;
}
