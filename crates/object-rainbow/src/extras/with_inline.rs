use std::ops::Deref;

use object_rainbow_derive::pod;

use crate::{CanonicalExtra, ToCanonicalExtra, inline_extra::ReplaceExtra, map_extra::MappedExtra};

#[pod(no_ord)]
pub struct WithInline<T, E = <T as CanonicalExtra>::Extra> {
    inner: MappedExtra<T, ReplaceExtra<E>>,
}

impl<T: ToCanonicalExtra> WithInline<T> {
    pub fn new(value: T) -> Self {
        Self {
            inner: MappedExtra(ReplaceExtra(value.canonical_extra()), value),
        }
    }

    pub fn as_inner(&self) -> &T {
        &self.inner
    }
}

impl<T: ToCanonicalExtra> Deref for WithInline<T> {
    type Target = T;

    fn deref(&self) -> &Self::Target {
        self.as_inner()
    }
}
