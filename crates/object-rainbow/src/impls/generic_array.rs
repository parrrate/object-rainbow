use std::ops::{Div, Mul};

use generic_array::sequence::Unflatten;

use crate::{array_niche::ArrayNiche, *};

impl<T: InlineOutput, N: ArrayLength> ToOutput for GenericArray<T, N> {
    fn to_output(&self, output: &mut (impl ?Sized + Output)) {
        T::slice_to_output(self, output);
    }
}

impl<T: InlineOutput, N: ArrayLength> InlineOutput for GenericArray<T, N> {}

impl<T: ListHashes, N: ArrayLength> ListHashes for GenericArray<T, N> {
    fn list_hashes(&self, f: &mut (impl ?Sized + FnMut(Hash))) {
        self.iter_list_hashes(f);
    }
}

impl<T: Topological, N: ArrayLength> Topological for GenericArray<T, N> {
    fn traverse(&self, visitor: &mut (impl ?Sized + PointVisitor)) {
        self.iter_traverse(visitor);
    }
}

impl<T: Size, N: ArrayLength> Size for GenericArray<T, N>
where
    N: Mul<T::Size, Output: Unsigned>,
{
    type Size = <N as Mul<T::Size>>::Output;
}

impl<T: ParseInline<I>, N: ArrayLength, I: ParseInput> Parse<I> for GenericArray<T, N> {
    fn parse(input: I) -> crate::Result<Self> {
        Self::parse_as_inline(input)
    }
}

impl<T: ParseInline<I>, N: ArrayLength, I: ParseInput> ParseInline<I> for GenericArray<T, N> {
    fn parse_inline(input: &mut I) -> crate::Result<Self> {
        input.parse_generic_array()
    }
}

impl<T: ByteOrd + InlineOutput, N: ArrayLength> ByteOrd for GenericArray<T, N> {
    fn bytes_cmp(&self, other: &Self) -> Ordering {
        self.iter_bytes_cmp(other)
    }
}

impl<T, N: ArrayLength, M> MaybeHasNiche for GenericArray<T, N>
where
    ArrayNiche<T, N>: MaybeHasNiche<MnArray = M>,
{
    type MnArray = M;
}

impl<T: FromSized, N: ArrayLength> FromSized for GenericArray<T, N>
where
    N: Mul<T::Size, Output: ArrayLength + ArraySize + Div<T::Size, Output = N>>,
{
    fn from_sized(data: &GenericArray<u8, Self::Size>) -> Self {
        data.unflatten().map(T::from_sized)
    }
}
