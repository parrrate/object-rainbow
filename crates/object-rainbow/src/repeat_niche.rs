use std::ops::Mul;

use generic_array::sequence::{Flatten, GenericSequence};
use typenum::{B0, B1};

use crate::*;

pub struct RepeatNiche<M, N>(M, N);

impl<M: Niche<NeedsTag = B1, Cut = B0>, N: ArrayLength, K: ArrayLength> Niche for RepeatNiche<M, N>
where
    M::N: Mul<N, Output = K>,
{
    type NeedsTag = B1;
    type Cut = B0;
    type N = K;
    fn niche() -> GenericArray<u8, Self::N> {
        GenericArray::<_, N>::repeat(M::niche()).flatten()
    }
    type Next = Self;
}
