use object_rainbow_derive::pod;

use crate::{extras::Extras, object_marker::ObjectMarker};

#[pod]
pub struct ParseBytes<F, T, E = ()> {
    extra: Extras<E>,
    bytes: F,
    _object: ObjectMarker<T>,
}
