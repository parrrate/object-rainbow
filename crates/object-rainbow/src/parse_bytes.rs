use object_rainbow_derive::{CanonicalExtra, ToCanonicalExtra};

use crate::{
    Equivalent, ExtraFor, Fetch, FetchBytes, FullHash, JustHash, Singular, SingularFetch,
    Topological, Traversible, assert_impl, extras::Extras, object_marker::ObjectMarker, pod,
};

#[pod(no_topology)]
#[derive(FetchBytes, Singular, CanonicalExtra, ToCanonicalExtra)]
pub struct ParseBytes<F, T, E = ()> {
    extra: Extras<E>,
    fetch: F,
    _object: ObjectMarker<T>,
}

impl<F, T, E> AsRef<E> for ParseBytes<F, T, E> {
    fn as_ref(&self) -> &E {
        &self.extra
    }
}

impl<F: 'static + Clone + JustHash, T: Traversible, E: 'static + Send + Sync + Clone + ExtraFor<T>>
    Topological for ParseBytes<F, T, E>
{
    fn traverse(&self, visitor: &mut (impl ?Sized + crate::PointVisitor)) {
        visitor.visit(self);
    }
}

assert_impl!(
    impl<F, T, E> Clone for ParseBytes<F, T, E>
    where
        F: Clone,
        E: Clone,
    {
    }
);

impl<F: Singular, T: FullHash, E: Send + Sync + ExtraFor<T>> Fetch for ParseBytes<F, T, E> {
    type T = T;

    fn fetch(&'_ self) -> crate::FailFuture<'_, Self::T> {
        self.fetch_checked()
    }

    fn try_fetch_local(&self) -> object_rainbow::Result<Option<Self::T>> {
        self.try_fetch_local_checked()
    }
}

impl<F, T, E> ParseBytes<F, T, E> {
    pub fn from_inner(fetch: F, extra: E) -> Self {
        Self {
            extra: Extras(extra),
            fetch,
            _object: Default::default(),
        }
    }
}

impl<F, U: 'static + Equivalent<T>, T: 'static, Extra> Equivalent<ParseBytes<F, T, Extra>>
    for ParseBytes<F, U, Extra>
{
    fn into_equivalent(self) -> ParseBytes<F, T, Extra> {
        ParseBytes {
            extra: self.extra,
            fetch: self.fetch,
            _object: Default::default(),
        }
    }

    fn from_equivalent(object: ParseBytes<F, T, Extra>) -> Self {
        Self {
            extra: object.extra,
            fetch: object.fetch,
            _object: Default::default(),
        }
    }
}
