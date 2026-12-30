use object_rainbow_derive::CanonicalExtra;

use crate::{FetchBytes, Singular, assert_impl, extras::Extras, object_marker::ObjectMarker, pod};

#[pod]
#[derive(FetchBytes, Singular, CanonicalExtra)]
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

assert_impl!(
    impl<F, T, E> Clone for ParseBytes<F, T, E>
    where
        F: Clone,
        E: Clone,
    {
    }
);
