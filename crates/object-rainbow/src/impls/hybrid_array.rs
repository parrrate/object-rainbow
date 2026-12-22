use std::ops::Mul;

use hybrid_array::{Array, ArraySize};

use crate::*;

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
