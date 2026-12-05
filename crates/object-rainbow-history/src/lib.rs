#![forbid(unsafe_code)]
#![cfg_attr(docsrs, feature(doc_cfg))]
#![cfg_attr(docsrs, doc(cfg_hide(doc)))]

use futures_util::TryStreamExt;
use object_rainbow::{
    Component, Inline, InlineOutput, ListHashes, MaybeHasNiche, Object, Parse, ParseInline, Size,
    ToOutput, Topological, Traversible, assert_impl,
};
use object_rainbow_apply::Apply;
use object_rainbow_chain_tree::ChainTree;

#[derive(
    ToOutput, InlineOutput, ListHashes, Topological, Parse, ParseInline, Size, MaybeHasNiche,
)]
/// [`ChainTree`] of diff/"tree" pairs where each next tree is formed by [`Apply`]ing that diff to
/// the previous tree.
pub struct History<T, D>(ChainTree<(T, D)>);

assert_impl!(
    impl<T, D, E> Inline<E> for History<T, D>
    where
        E: 'static + Send + Sync + Clone,
        T: Inline<E>,
        D: Object<E>,
    {
    }
);

impl<T, D> Clone for History<T, D> {
    fn clone(&self) -> Self {
        Self(self.0.clone())
    }
}

impl<T, D> History<T, D> {
    /// [`History`] with no diffs so far.
    pub const ROOT: Self = Self(ChainTree::EMPTY);
}

impl<T, D> Default for History<T, D> {
    fn default() -> Self {
        Self(Default::default())
    }
}

impl<T, D> History<T, D> {
    /// Same as [`History::ROOT`].
    pub const fn new() -> Self {
        Self::ROOT
    }
}

impl<T: Component + Default + Apply<D>, D: Clone + Traversible> History<T, D> {
    /// [`Apply`] the diff and push new tree. If the diff didn't change the tree, don't push
    /// anything.
    pub async fn commit(&mut self, diff: D) -> object_rainbow::Result<T::Output> {
        let mut tree = self.tree().await?;
        let hash = tree.full_hash();
        let o = tree.apply(diff.clone()).await?;
        if hash != tree.full_hash() {
            self.0.push((tree, diff)).await?;
        }
        Ok(o)
    }

    /// Validate that, assuming `self` is correct, `other` can be constructed by applying diffs
    /// which are in it.
    pub async fn check_forward(&self, other: &Self) -> object_rainbow::Result<()> {
        other
            .0
            .diff(&self.0)
            .and_then(async |node| {
                let diff = node.value().1.clone();
                let mut tree = node
                    .prev()
                    .last()
                    .await?
                    .map(|(tree, _)| tree)
                    .unwrap_or_default();
                let hash = tree.full_hash();
                tree.apply(diff).await?;
                let new_hash = tree.full_hash();
                if new_hash == hash {
                    Err(object_rainbow::error_consistency!("noop diff"))
                } else if new_hash == node.value().0.full_hash() {
                    Ok(())
                } else {
                    Err(object_rainbow::error_consistency!(
                        "diff doesn't match the new tree",
                    ))
                }
            })
            .try_collect()
            .await
    }

    /// Fast-forward `self` to `other`. `*self = other` but validated through
    /// [`Self::check_forward`].
    pub async fn forward(&mut self, other: Self) -> object_rainbow::Result<()> {
        self.check_forward(&other).await?;
        *self = other;
        Ok(())
    }

    /// Latest pushed tree, or [`Default::default`] if `self` is [`History::ROOT`].
    pub async fn tree(&self) -> object_rainbow::Result<T> {
        Ok(self
            .0
            .last()
            .await?
            .map(|(tree, _)| tree)
            .unwrap_or_default())
    }

    pub async fn len(&self) -> object_rainbow::Result<u64> {
        self.0.len().await
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// Rebase `self` onto `other`.
    pub async fn rebase(&mut self, base: &Self) -> object_rainbow::Result<()> {
        let mut base = base.clone();
        base.rebase_other(self).await?;
        *self = base;
        Ok(())
    }

    /// Rebase `other` onto `self`.
    pub async fn rebase_other(&mut self, other: &Self) -> object_rainbow::Result<()> {
        let common_ancestor = self.0.common_ancestor(&[&other.0]).await?;
        let diff = other
            .0
            .diff_backwards(&common_ancestor)
            .map_ok(|node| node.value().1.clone())
            .try_collect::<Vec<_>>()
            .await?;
        for diff in diff.into_iter().rev() {
            self.commit(diff).await?;
        }
        Ok(())
    }
}

impl<T: Component + Default + Apply<D>, D: Clone + Traversible> Apply<D> for History<T, D> {
    type Output = T::Output;

    fn apply(
        &mut self,
        diff: D,
    ) -> impl Send + Future<Output = object_rainbow::Result<Self::Output>> {
        self.commit(diff)
    }
}
