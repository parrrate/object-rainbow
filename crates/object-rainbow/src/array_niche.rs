use typenum::{B0, B1, IsGreater, U0, U1};

use crate::{repeat_niche::RepeatNiche, *};

pub trait WideNiche<T, N> {
    type MnArray;
}

impl<T, N> WideNiche<T, N> for (B1, B1) {
    type MnArray = NoNiche<ZeroNiche<U0>>;
}

impl<T: MaybeHasNiche<MnArray: MnArray<MaybeNiche = M>>, N, M> WideNiche<T, N> for (B1, B0) {
    type MnArray = NoNiche<RepeatNiche<M, N>>;
}

pub struct ForceCut<M>(M);

impl<M: Niche<NeedsTag = B0>> Niche for ForceCut<M> {
    type NeedsTag = B0;
    type Cut = B1;
    type N = M::N;
    fn niche() -> GenericArray<u8, Self::N> {
        M::niche()
    }
    type Next = ForceCut<M::Next>;
}

impl<T: MaybeHasNiche<MnArray: MnArray<MaybeNiche = M>>, N, B, M> WideNiche<T, N> for (B0, B) {
    type MnArray = SomeNiche<ForceCut<M>>;
}

pub trait MoreThan1<T, N> {
    type MnArray;
}

impl<
    T: MaybeHasNiche<MnArray: MnArray<MaybeNiche: Niche<NeedsTag = NeedsTag, Cut = Cut>>>,
    N,
    NeedsTag,
    Cut,
> MoreThan1<T, N> for B1
where
    (NeedsTag, Cut): WideNiche<T, N>,
{
    type MnArray = <(NeedsTag, Cut) as WideNiche<T, N>>::MnArray;
}

impl<T: MaybeHasNiche, N> MoreThan1<T, N> for B0 {
    type MnArray = T::MnArray;
}

pub trait MoreThan0<T, N> {
    type MnArray;
}

impl<T, N: IsGreater<U1, Output = B>, B: MoreThan1<T, N>> MoreThan0<T, N> for B1 {
    type MnArray = B::MnArray;
}

impl<T, N> MoreThan0<T, N> for B0 {
    type MnArray = NoNiche<ZeroNoNiche<U0>>;
}

pub struct ArrayNiche<T, N>(T, N);

impl<T, N: ArrayLength + IsGreater<U0, Output = B>, B: MoreThan0<T, N>> MaybeHasNiche
    for ArrayNiche<T, N>
{
    type MnArray = B::MnArray;
}
