use hybrid_array::{Array, ArraySize};

use crate::*;

impl<T: InlineOutput, N: ArraySize> ToOutput for Array<T, N> {
    fn to_output(&self, output: &mut (impl ?Sized + Output)) {
        T::slice_to_output(self, output);
    }
}

impl<T: InlineOutput, N: ArraySize> InlineOutput for Array<T, N> {}
