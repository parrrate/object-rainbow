use crate::{po::Po, *};

#[derive(
    Debug,
    ToOutput,
    InlineOutput,
    ListHashes,
    Topological,
    Clone,
    Copy,
    Size,
    MaybeHasNiche,
    PartialEq,
    Eq,
    Default,
    Hash,
)]
pub struct MappedExtra<T, M = ()>(pub M, pub T);

impl<T, M: Default> From<T> for MappedExtra<T, M> {
    fn from(inner: T) -> Self {
        Self(Default::default(), inner)
    }
}

impl<T: IntoIterator, M> IntoIterator for MappedExtra<T, M> {
    type Item = T::Item;

    type IntoIter = T::IntoIter;

    fn into_iter(self) -> Self::IntoIter {
        self.1.into_iter()
    }
}

impl<T, U: Equivalent<T>, M> Equivalent<MappedExtra<T, M>> for MappedExtra<U, M> {
    fn into_equivalent(self) -> MappedExtra<T, M> {
        MappedExtra(self.0, self.1.into_equivalent())
    }

    fn from_equivalent(mapped: MappedExtra<T, M>) -> Self {
        Self(mapped.0, mapped.1.equivalent_for())
    }
}

impl<T, M> Deref for MappedExtra<T, M> {
    type Target = T;

    fn deref(&self) -> &Self::Target {
        &self.1
    }
}

impl<T, M> DerefMut for MappedExtra<T, M> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.1
    }
}

#[derive_for_wrapped]
pub trait Map<Arg: 'static + Clone = ()> {
    type Mapped: 'static + Clone;
    fn map(&self, arg: Arg) -> Self::Mapped;
}

pub trait TryMap<Arg: 'static + Clone> {
    type Mapped: 'static + Clone;
    fn map(&self, arg: Arg) -> crate::Result<Self::Mapped>;
}

impl<Arg: 'static + Clone, M: Map<Arg>> TryMap<Arg> for M {
    type Mapped = M::Mapped;

    fn map(&self, arg: Arg) -> crate::Result<Self::Mapped> {
        Ok(self.map(arg))
    }
}

impl<
    M: 'static + Send + Sync + Clone + ParseInline<I> + TryMap<X, Mapped = E>,
    E: 'static + Send + Sync + Clone,
    X: 'static + Send + Sync + Clone,
    T: for<'a> Parse<Input<'a, E>>,
    I: PointInput<Extra = X>,
> Parse<I> for MappedExtra<T, M>
{
    fn parse(mut input: I) -> crate::Result<Self> {
        let m = input.parse_inline::<M>()?;
        let x = input.extra().clone();
        let Po(t) = input.parse_extra(m.map(x)?)?;
        Ok(Self(m, t))
    }
}

impl<
    M: 'static + Send + Sync + Clone + ParseInline<I> + TryMap<X, Mapped = E>,
    E: 'static + Send + Sync + Clone,
    X: 'static + Send + Sync + Clone,
    T: for<'a> ParseInline<Input<'a, E>>,
    I: PointInput<Extra = X>,
> ParseInline<I> for MappedExtra<T, M>
{
    fn parse_inline(input: &mut I) -> crate::Result<Self> {
        let m = input.parse_inline::<M>()?;
        let x = input.extra().clone();
        let Po(t) = input.parse_inline_extra(m.map(x)?)?;
        Ok(Self(m, t))
    }
}
