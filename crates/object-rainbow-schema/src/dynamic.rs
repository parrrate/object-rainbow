use std::sync::Arc;

use object_rainbow::inline_extra::ReplaceExtra;

use crate::*;

#[derive(Debug, ToOutput, InlineOutput, ListHashes, Topological, Parse, ParseInline, PartialEq)]
pub struct InlineDynamic(pub MappedExtra<Arc<InlineValue>, ReplaceExtra<Arc<InlineSchema>>>);

assert_impl!(
    impl<E> Inline<E> for InlineDynamic where E: 'static + Send + Sync + Clone {}
);

impl InlineDynamic {
    pub fn new(value: Arc<InlineValue>) -> Self {
        Self(MappedExtra(ReplaceExtra(value.canonical_extra()), value))
    }

    pub fn value(&self) -> Arc<InlineValue> {
        self.0.1.clone()
    }
}
