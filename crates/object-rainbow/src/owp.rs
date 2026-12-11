use std::{
    ops::Bound,
    pin::Pin,
    task::{Context, Poll},
};

use owp::{Owp, OwpBounds, OwpBoundsOwned};
use pin_project::pin_project;

use crate::ToOutput;

pub trait RainbowOwp: Owp<Error = object_rainbow::Error> {
    fn output_bounds(self) -> OutputBounds<Self>
    where
        Self: Sized,
    {
        OutputBounds { owp: self }
    }
}

impl<O: ?Sized + Owp<Error = object_rainbow::Error>> RainbowOwp for O {}

#[pin_project]
pub struct OutputBounds<O> {
    #[pin]
    owp: O,
}

impl<O> OutputBounds<O> {
    fn inner(self: Pin<&mut Self>) -> Pin<&mut O> {
        self.project().owp
    }
}

impl<O: Owp> Owp for OutputBounds<O> {
    type Item = O::Item;
    type Error = O::Error;

    fn poll_min(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
    ) -> Poll<Result<Option<Self::Item>, Self::Error>> {
        self.inner().poll_min(cx)
    }

    fn poll_max(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
    ) -> Poll<Result<Option<Self::Item>, Self::Error>> {
        self.inner().poll_max(cx)
    }
}

impl<O: Owp + OwpBoundsOwned<Vec<u8>>, T: ToOutput> OwpBounds<T> for OutputBounds<O> {
    fn set_min(self: Pin<&mut Self>, min: Bound<&T>) {
        self.inner().set_min(min.map(ToOutput::output));
    }

    fn set_max(self: Pin<&mut Self>, max: Bound<&T>) {
        self.inner().set_max(max.map(ToOutput::output));
    }
}
