use object_rainbow_derive::derive_for_wrapped;

pub mod collect;
pub mod compose;
pub mod flatten;
pub mod fmap;
pub mod identity;
pub mod item;
pub mod option;
pub mod s;
pub mod to_hash;
pub mod unique_sorted;

#[derive_for_wrapped]
pub trait Map<Arg: 'static + Clone = ()> {
    type Mapped: 'static + Clone;
    fn map(&self, arg: Arg) -> Self::Mapped;
}

pub trait TryMap<Arg: 'static + Clone> {
    type Mapped: 'static + Clone;
    fn map(&self, arg: Arg) -> crate::Result<Self::Mapped>;
}

impl<Arg: 'static + Clone, M: Map<Arg>> TryMap<Arg> for M {
    type Mapped = M::Mapped;

    fn map(&self, arg: Arg) -> crate::Result<Self::Mapped> {
        Ok(self.map(arg))
    }
}
