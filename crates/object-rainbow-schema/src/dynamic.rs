use std::sync::Arc;

use object_rainbow::extras::with_inline::WithInline;

use crate::*;

#[derive(Debug, ToOutput, InlineOutput, ListHashes, Topological, Parse, ParseInline, PartialEq)]
pub struct InlineDynamic(WithInline<Arc<InlineValue>>);

assert_impl!(
    impl<E> Inline<E> for InlineDynamic where E: 'static + Send + Sync + Clone {}
);

impl InlineDynamic {
    pub fn new(value: Arc<InlineValue>) -> Self {
        Self(value.into())
    }

    pub fn value(&self) -> Arc<InlineValue> {
        self.0.as_inner().clone()
    }
}
