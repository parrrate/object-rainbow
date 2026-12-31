use std::sync::Arc;

use object_rainbow::{
    CanonicalObject, ExtraFor, ListHashes, ParseAs, ParseSliceExtra, Resolve, ToOutput,
    Topological, object_marker::ObjectMarker,
};
use object_rainbow_opaque::{Opaque, OpaqueParser};

struct ExternalObject {
    x: usize,
}

impl ToOutput for ExternalObject {
    fn to_output(&self, output: &mut (impl ?Sized + object_rainbow::Output)) {
        (self.x as u64).to_output(output);
    }
}

impl ListHashes for ExternalObject {}
impl Topological for ExternalObject {}

#[derive(Clone)]
struct ExternalParser;

impl ExtraFor<ExternalObject> for ExternalParser {
    fn parse(&self, data: &[u8], _: &Arc<dyn Resolve>) -> object_rainbow::Result<ExternalObject> {
        Ok(ExternalObject {
            x: data
                .parse_as::<u64>()?
                .try_into()
                .map_err(|_| object_rainbow::Error::UnsupportedLength)?,
        })
    }
}

impl CanonicalObject for ExternalParser {
    type Object = ExternalObject;
}

fn main() -> object_rainbow::Result<()> {
    smol::block_on(async move {
        let x = Opaque::parse_slice_extra(
            &123u64.vec(),
            &(Arc::new(Vec::new()) as _),
            &(Arc::new(OpaqueParser {
                extra: ExternalParser,
                object: ObjectMarker::<ExternalObject>::new(),
            }) as _),
        )?
        .0
        .any_ref()
        .downcast_ref::<ExternalObject>()
        .unwrap()
        .x;
        assert_eq!(x, 123);
        Ok(())
    })
}
