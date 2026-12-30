use std::sync::Arc;

use object_rainbow::{
    ExtraFor, ListHashes, ParseAs, ParseSliceExtra, Resolve, ToOutput, Topological,
    object_marker::ObjectMarker,
};
use object_rainbow_opaque::{Opaque, OpaqueFactory};

struct External {
    x: usize,
}

impl ToOutput for External {
    fn to_output(&self, output: &mut (impl ?Sized + object_rainbow::Output)) {
        (self.x as u64).to_output(output);
    }
}

impl ListHashes for External {}
impl Topological for External {}

#[derive(Clone)]
struct ExternalFactory;

impl ExtraFor<External> for ExternalFactory {
    fn parse(&self, data: &[u8], _: &Arc<dyn Resolve>) -> object_rainbow::Result<External> {
        Ok(External {
            x: data
                .parse_as::<u64>()?
                .try_into()
                .map_err(|_| object_rainbow::Error::UnsupportedLength)?,
        })
    }
}

fn main() -> object_rainbow::Result<()> {
    smol::block_on(async move {
        let x = Opaque::parse_slice_extra(
            &123u64.vec(),
            &(Arc::new(Vec::new()) as _),
            &(Arc::new(OpaqueFactory {
                extra: ExternalFactory,
                object: ObjectMarker::<External>::new(),
            }) as _),
        )?
        .0
        .any_ref()
        .downcast_ref::<External>()
        .unwrap()
        .x;
        assert_eq!(x, 123);
        Ok(())
    })
}
