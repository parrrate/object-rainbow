use crate::*;

/// Parse [`Object`].
pub struct Po<T>(pub T);

impl<I: PointInput<Extra = E>, E: 'static + Clone, T: for<'a> Parse<Input<'a, E>>> Parse<I>
    for Po<T>
{
    fn parse(input: I) -> crate::Result<Self> {
        input.consume_regular(|input| input.parse()).map(Self)
    }
}
