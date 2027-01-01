use std::sync::Arc;

use object_rainbow::{
    AsAny, CanonicalObject, ExtraFor, ExtraForInline, Fetch, FetchBytes, Hash, InlineOutput,
    ListHashes, Output, Parse, ParseAsInline, ParseInline, PointInput, PointVisitor, Singular,
    SingularFetch, ToOutput, Topological, Traversible, object_marker::ObjectMarker, pod,
};

pub trait ToOutputDyn {
    fn to_output_dyn(&self, output: &mut dyn Output);
}

impl<T: ?Sized + ToOutput> ToOutputDyn for T {
    fn to_output_dyn(&self, output: &mut dyn Output) {
        self.to_output(output);
    }
}

pub trait InlineOutputDyn: ToOutputDyn {}

impl<T: ?Sized + InlineOutput> InlineOutputDyn for T {}

pub trait ListHashesDyn {
    fn list_hashes_dyn(&self, f: &mut dyn FnMut(Hash));
}

impl<T: ?Sized + ListHashes> ListHashesDyn for T {
    fn list_hashes_dyn(&self, f: &mut dyn FnMut(Hash)) {
        self.list_hashes(f);
    }
}

pub trait PointVisitorDyn {
    fn visit_dyn(&mut self, point: Arc<dyn SingularFetch<T = Arc<dyn TraversibleDyn>>>);
}

pub trait TopologicalDyn: ListHashesDyn {
    fn traverse_dyn(&self, visitor: &mut dyn PointVisitorDyn);
}

pub trait TraversibleDyn: 'static + Send + Sync + ToOutputDyn + TopologicalDyn + AsAny {}

impl<T: 'static + ?Sized + Send + Sync + ToOutputDyn + TopologicalDyn + AsAny> TraversibleDyn
    for T
{
}

pub trait InlineTraversibleDyn: TraversibleDyn + InlineOutputDyn {}

impl<T: ?Sized + TraversibleDyn + InlineOutputDyn> InlineTraversibleDyn for T {}

impl dyn InlineTraversibleDyn {
    pub fn as_non_inline(&self) -> &dyn TraversibleDyn {
        self
    }

    pub fn into_non_inline(self: Arc<Self>) -> Arc<dyn TraversibleDyn> {
        self
    }
}

impl ToOutput for dyn TraversibleDyn {
    fn to_output(&self, output: &mut (impl ?Sized + Output)) {
        self.to_output_dyn(&mut &mut *output);
    }
}

impl ToOutput for dyn InlineTraversibleDyn {
    fn to_output(&self, output: &mut (impl ?Sized + Output)) {
        self.as_non_inline().to_output(output);
    }
}

impl InlineOutput for dyn InlineTraversibleDyn {}

impl ListHashes for dyn TraversibleDyn {
    fn list_hashes(&self, f: &mut (impl ?Sized + FnMut(Hash))) {
        self.list_hashes_dyn(&mut &mut *f);
    }
}

impl ListHashes for dyn InlineTraversibleDyn {
    fn list_hashes(&self, f: &mut (impl ?Sized + FnMut(Hash))) {
        self.as_non_inline().list_hashes(f);
    }
}

impl<T: ?Sized + PointVisitor> PointVisitorDyn for T {
    fn visit_dyn(&mut self, point: Arc<dyn SingularFetch<T = Arc<dyn TraversibleDyn>>>) {
        self.visit(&point);
    }
}

impl Topological for dyn TraversibleDyn {
    fn traverse(&self, visitor: &mut (impl ?Sized + object_rainbow::PointVisitor)) {
        self.traverse_dyn(&mut &mut *visitor);
    }
}

impl Topological for dyn InlineTraversibleDyn {
    fn traverse(&self, visitor: &mut (impl ?Sized + PointVisitor)) {
        self.as_non_inline().traverse(visitor);
    }
}

#[derive(FetchBytes, Singular)]
struct FetchDyn<T> {
    fetch: T,
}

impl<T: Fetch<T: Traversible>> Fetch for FetchDyn<T> {
    type T = Arc<dyn TraversibleDyn>;

    fn fetch(&'_ self) -> object_rainbow::FailFuture<'_, Self::T> {
        Box::pin(async move { Ok(Arc::new(self.fetch.fetch().await?) as _) })
    }
}

impl PointVisitor for dyn '_ + PointVisitorDyn {
    fn visit(&mut self, point: &(impl 'static + SingularFetch<T: Traversible> + Clone)) {
        self.visit_dyn(Arc::new(FetchDyn {
            fetch: point.clone(),
        }));
    }
}

impl<T: Traversible> TopologicalDyn for T {
    fn traverse_dyn(&self, visitor: &mut dyn PointVisitorDyn) {
        self.traverse(visitor);
    }
}

pub struct ParsedOpaque(pub Arc<dyn TraversibleDyn>);

#[derive(ParseAsInline)]
pub struct ParsedOpaqueInline(pub Arc<dyn InlineTraversibleDyn>);

impl<T: 'static + TraversibleDyn> From<T> for ParsedOpaque {
    fn from(object: T) -> Self {
        Self(Arc::new(object))
    }
}

impl<T: 'static + InlineTraversibleDyn> From<T> for ParsedOpaqueInline {
    fn from(object: T) -> Self {
        Self(Arc::new(object))
    }
}

#[derive(ToOutput, ListHashes, Topological, Clone)]
pub struct Opaque(pub Arc<dyn TraversibleDyn>);

#[derive(ToOutput, ListHashes, Topological, Clone, ParseAsInline)]
pub struct OpaqueInline(pub Arc<dyn InlineTraversibleDyn>);

pub type OpaqueExtra = Arc<dyn ExtraFor<ParsedOpaque> + Send + Sync + 'static>;

pub type OpaqueInlineExtra = Arc<dyn ExtraForInline<ParsedOpaqueInline> + Send + Sync + 'static>;

impl<I: PointInput<Extra = OpaqueExtra>> Parse<I> for Opaque {
    fn parse(input: I) -> object_rainbow::Result<Self> {
        let extra = input.extra().clone();
        let resolve = input.resolve().clone();
        Ok(Self((*extra).parse(&input.parse_all()?, &resolve)?.0))
    }
}

impl<I: PointInput<Extra = OpaqueInlineExtra>> ParseInline<I> for OpaqueInline {
    fn parse_inline(input: &mut I) -> object_rainbow::Result<Self> {
        let extra = input.extra().clone();
        input.borrow_regular(|input| {
            input.with_inline_extra((), |input| extra.parse_for_inline(input))
        })
    }
}

#[pod]
pub struct OpaqueParser<Extra, T> {
    pub extra: Extra,
    pub object: ObjectMarker<T>,
}

impl<
    Extra: Clone + ExtraFor<T>,
    T: Send + Sync + Traversible,
    I: PointInput<Extra = OpaqueParser<Extra, T>>,
> Parse<I> for ParsedOpaque
{
    fn parse(input: I) -> object_rainbow::Result<Self> {
        let extra = input.extra().clone();
        let resolve = input.resolve().clone();
        Ok(Self(Arc::new(
            extra.extra.parse(&input.parse_all()?, &resolve)?,
        )))
    }
}

impl<
    Extra: 'static + Clone + ExtraForInline<T>,
    T: Send + Sync + Traversible + InlineOutput,
    I: PointInput<Extra = OpaqueParser<Extra, T>>,
> ParseInline<I> for ParsedOpaqueInline
{
    fn parse_inline(input: &mut I) -> object_rainbow::Result<Self> {
        let extra = input.extra().clone();
        Ok(Self(Arc::new(input.borrow_regular(|input| {
            input.with_inline_extra((), |input| extra.parse_for_inline(input))
        })?)))
    }
}

impl<Extra: CanonicalObject<Object = T>, T> From<Extra> for OpaqueParser<Extra, T> {
    fn from(extra: Extra) -> Self {
        Self {
            extra,
            object: Default::default(),
        }
    }
}

impl From<OpaqueInline> for Opaque {
    fn from(OpaqueInline(object): OpaqueInline) -> Self {
        Self(object)
    }
}
