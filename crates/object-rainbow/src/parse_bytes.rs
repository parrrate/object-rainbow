use crate::{FetchBytes, Singular, assert_impl, extras::Extras, object_marker::ObjectMarker, pod};

#[pod]
#[derive(FetchBytes, Singular)]
pub struct ParseBytes<F, T, E = ()> {
    extra: Extras<E>,
    fetch: F,
    _object: ObjectMarker<T>,
}

assert_impl!(
    impl<F, T, E> Clone for ParseBytes<F, T, E>
    where
        F: Clone,
        E: Clone,
    {
    }
);
