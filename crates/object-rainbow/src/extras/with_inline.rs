use object_rainbow_derive::pod;

use crate::{CanonicalExtra, inline_extra::ReplaceExtra, map_extra::MappedExtra};

#[pod(no_ord)]
pub struct WithInline<T, E = <T as CanonicalExtra>::Extra> {
    inner: MappedExtra<T, ReplaceExtra<E>>,
}
