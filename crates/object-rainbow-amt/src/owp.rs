use std::{
    collections::VecDeque,
    ops::Bound,
    pin::Pin,
    sync::Arc,
    task::{Context, Poll, Wake, Waker, ready},
};

use futures_util::task::AtomicWaker;
use object_rainbow::{Component, FailFuture, extras::map_extra::MappedExtra, owp::RainbowOwp};
use owp::{Owp, OwpBounds, OwpBoundsOwned, util::intersect};

use crate::{AmtMap, private::Node};

impl<K: Component, V: Component> Node<K, V> {
    fn owp(self) -> impl RainbowOwp<Item = (K, V)> + OwpBoundsOwned<Vec<u8>> {
        let wakers = Arc::<Wakers>::default();
        let waker = wakers.clone().into();
        NodeOwp {
            q: [(Vec::new(), self)].into(),
            bound_min: Bound::Unbounded,
            bound_max: Bound::Unbounded,
            waiting_min: Default::default(),
            waiting_max: Default::default(),
            wakers,
            waker,
        }
    }
}

type Batch<K, V> = Vec<(Vec<u8>, Node<K, V>)>;
type Waiting<K, V> = Option<(Vec<u8>, FailFuture<'static, Batch<K, V>>)>;

#[derive(Default)]
struct Wakers {
    min: AtomicWaker,
    max: AtomicWaker,
}

impl Wake for Wakers {
    fn wake(self: Arc<Self>) {
        self.wake_by_ref();
    }

    fn wake_by_ref(self: &Arc<Self>) {
        self.min.wake();
        self.max.wake();
    }
}

struct NodeOwp<K, V> {
    q: VecDeque<(Vec<u8>, Node<K, V>)>,
    bound_min: Bound<Vec<u8>>,
    bound_max: Bound<Vec<u8>>,
    waiting_min: Waiting<K, V>,
    waiting_max: Waiting<K, V>,
    wakers: Arc<Wakers>,
    waker: Waker,
}

impl<K, V> Unpin for NodeOwp<K, V> {}

impl<K, V> NodeOwp<K, V> {
    fn cutoff_min(&self, prefix: &[u8]) -> bool {
        match self.bound_min.as_ref() {
            Bound::Excluded(min) if *min == prefix => true,
            Bound::Included(min) | Bound::Excluded(min) if min.starts_with(prefix) => false,
            Bound::Included(min) | Bound::Excluded(min) if *prefix < **min => true,
            _ => false,
        }
    }

    fn cutoff_max(&self, prefix: &[u8]) -> bool {
        match self.bound_max.as_ref() {
            Bound::Excluded(max) if *max == prefix => true,
            Bound::Included(max) | Bound::Excluded(max) if *prefix > **max => true,
            _ => false,
        }
    }
}

impl<K: Component, V: Component> Owp for NodeOwp<K, V> {
    type Item = (K, V);
    type Error = object_rainbow::Error;

    fn poll_min(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
    ) -> Poll<Result<Option<Self::Item>, Self::Error>> {
        let this = self.get_mut();
        this.wakers.min.register(cx.waker());
        loop {
            if let Some((_, fut)) = this.waiting_min.as_mut() {
                ready!(fut.as_mut().poll(&mut Context::from_waker(&this.waker)))?
                    .into_iter()
                    .rev()
                    .for_each(|x| this.q.push_front(x));
                this.waiting_min = None;
            }
            let Some((prefix, node)) = this.q.pop_front() else {
                if let Some(waiting) = this.waiting_max.take() {
                    this.waiting_min = Some(waiting);
                    continue;
                }
                return Poll::Ready(Ok(None));
            };
            if this.cutoff_min(&prefix) {
                continue;
            }
            match node {
                Node::Empty => {}
                Node::Leaf(k, MappedExtra(_, v)) => {
                    use std::ops::RangeBounds;
                    assert_eq!(prefix, Vec::<u8>::from(k.prefix().clone()));
                    let key = k.value().vec();
                    if (this.bound_min.as_ref(), this.bound_max.as_ref()).contains(&&key) {
                        assert!(this.waiting_min.is_none());
                        return Poll::Ready(Ok(Some((k.into_value(), v))));
                    }
                }
                Node::Sub(point) => {
                    assert!(this.waiting_min.is_none());
                    this.waiting_min = Some((
                        prefix.clone(),
                        Box::pin(async move {
                            let MappedExtra(sub, map) = point.fetch_move().await?;
                            let nodes = map
                                .into_iter()
                                .map(|(k, v)| {
                                    let prefix =
                                        [prefix.as_slice(), sub.0.as_slice(), &[k]].concat();
                                    (prefix, v.1)
                                })
                                .collect::<Vec<_>>();
                            Ok(nodes)
                        }),
                    ));
                }
            }
        }
    }

    fn poll_max(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
    ) -> Poll<Result<Option<Self::Item>, Self::Error>> {
        let this = self.get_mut();
        this.wakers.max.register(cx.waker());
        loop {
            if let Some((_, fut)) = this.waiting_max.as_mut() {
                ready!(fut.as_mut().poll(&mut Context::from_waker(&this.waker)))?
                    .into_iter()
                    .for_each(|x| this.q.push_back(x));
                this.waiting_max = None;
            }
            let Some((prefix, node)) = this.q.pop_back() else {
                if let Some(waiting) = this.waiting_min.take() {
                    this.waiting_max = Some(waiting);
                    continue;
                }
                return Poll::Ready(Ok(None));
            };
            if this.cutoff_max(&prefix) {
                continue;
            }
            match node {
                Node::Empty => {}
                Node::Leaf(k, MappedExtra(_, v)) => {
                    use std::ops::RangeBounds;
                    assert_eq!(prefix, Vec::<u8>::from(k.prefix().clone()));
                    let key = k.value().vec();
                    if (this.bound_min.as_ref(), this.bound_max.as_ref()).contains(&&key) {
                        assert!(this.waiting_max.is_none());
                        return Poll::Ready(Ok(Some((k.into_value(), v))));
                    }
                }
                Node::Sub(point) => {
                    assert!(this.waiting_max.is_none());
                    this.waiting_max = Some((
                        prefix.clone(),
                        Box::pin(async move {
                            let MappedExtra(sub, map) = point.fetch_move().await?;
                            let nodes = map
                                .into_iter()
                                .map(|(k, v)| {
                                    let prefix =
                                        [prefix.as_slice(), sub.0.as_slice(), &[k]].concat();
                                    (prefix, v.1)
                                })
                                .collect::<Vec<_>>();
                            Ok(nodes)
                        }),
                    ));
                }
            }
        }
    }
}

impl<K, V> OwpBoundsOwned<Vec<u8>> for NodeOwp<K, V> {
    fn set_min(self: Pin<&mut Self>, min: Bound<Vec<u8>>) {
        let this = self.get_mut();
        this.bound_min = intersect(
            std::mem::replace(&mut this.bound_min, Bound::Unbounded),
            min,
            |strict, other| strict > other,
        );
        if let Some((prefix, _)) = this.waiting_max.as_ref()
            && this.cutoff_min(prefix)
        {
            this.waiting_max = None;
            this.q.clear();
            this.waiting_min = None;
            this.wakers.wake_by_ref();
        } else if let Some((prefix, _)) = this.waiting_min.as_ref()
            && this.cutoff_min(prefix)
        {
            this.waiting_min = None;
            this.wakers.wake_by_ref();
        }
    }

    fn set_max(self: Pin<&mut Self>, max: Bound<Vec<u8>>) {
        let this = self.get_mut();
        this.bound_max = intersect(
            std::mem::replace(&mut this.bound_max, Bound::Unbounded),
            max,
            |strict, other| strict < other,
        );
        if let Some((prefix, _)) = this.waiting_min.as_ref()
            && this.cutoff_max(prefix)
        {
            this.waiting_min = None;
            this.q.clear();
            this.waiting_max = None;
            this.wakers.wake_by_ref();
        } else if let Some((prefix, _)) = this.waiting_max.as_ref()
            && this.cutoff_max(prefix)
        {
            this.waiting_max = None;
            this.wakers.wake_by_ref();
        }
    }
}

impl<K: Component, V: Component> AmtMap<K, V> {
    pub fn owp(&self) -> impl RainbowOwp<Item = (K, V)> + OwpBounds<K> {
        self.0.1.clone().owp().output_bounds()
    }

    pub fn into_owp(self) -> impl RainbowOwp<Item = (K, V)> + OwpBounds<K> {
        self.0.1.owp().output_bounds()
    }
}

#[cfg(test)]
mod test {
    use macro_rules_attribute::apply;
    use owp::{KvOwp, Owp, union, zip};
    use smol_macros::test;

    use crate::AmtMap;

    #[apply(test!)]
    async fn owp_increasing() -> object_rainbow::Result<()> {
        let original = [
            (*b"abcd", true),
            (*b"abce", true),
            (*b"abff", true),
            (*b"abfg", true),
            (*b"ahij", true),
            (*b"xxx1", true),
            (*b"xxx2", true),
            (*b"xxy1", true),
            (*b"xxy2", true),
        ];
        let map: AmtMap<[u8; 4], bool> = original.into_iter().collect();
        let mut items = Vec::new();
        map.owp()
            .try_for_each_increasing(|item| items.push(item))
            .await?;
        assert_eq!(items, original);
        Ok(())
    }

    #[apply(test!)]
    async fn owp_decreasing() -> object_rainbow::Result<()> {
        let mut original = [
            (*b"abcd", true),
            (*b"abce", true),
            (*b"abff", true),
            (*b"abfg", true),
            (*b"ahij", true),
            (*b"xxx1", true),
            (*b"xxx2", true),
            (*b"xxy1", true),
            (*b"xxy2", true),
        ];
        let map: AmtMap<[u8; 4], bool> = original.into_iter().collect();
        let mut items = Vec::new();
        map.owp()
            .try_for_each_decreasing(|item| items.push(item))
            .await?;
        original.reverse();
        assert_eq!(items, original);
        Ok(())
    }

    #[apply(test!)]
    async fn owp_bounds() -> object_rainbow::Result<()> {
        let original = [
            (*b"abcd", true),
            (*b"abce", true),
            (*b"abff", true),
            (*b"abfg", true),
            (*b"ahij", true),
            (*b"xxx1", true),
            (*b"xxx2", true),
            (*b"xxy1", true),
            (*b"xxy2", true),
        ];
        let map: AmtMap<[u8; 4], bool> = original.into_iter().collect();
        let mut items = Vec::new();
        map.owp()
            .with_bounds(b"abfg"..b"xxx2")
            .try_for_each_increasing(|item| items.push(item))
            .await?;
        assert_eq!(
            items,
            [(*b"abfg", true), (*b"ahij", true), (*b"xxx1", true),],
        );
        Ok(())
    }

    #[apply(test!)]
    async fn owp_union() -> object_rainbow::Result<()> {
        let a: AmtMap<[u8; 4], bool> = [
            (*b"abcd", true),
            (*b"abce", true),
            (*b"abff", true),
            (*b"ahij", true),
            (*b"xxx1", true),
            (*b"xxx2", true),
            (*b"xxy1", true),
            (*b"xxy2", true),
        ]
        .into_iter()
        .collect();
        let b: AmtMap<[u8; 4], bool> = [
            (*b"abcd", true),
            (*b"abce", true),
            (*b"abff", true),
            (*b"abfg", true),
            (*b"ahij", true),
            (*b"xxx2", true),
            (*b"xxy1", true),
            (*b"xxy2", true),
        ]
        .into_iter()
        .collect();
        let mut items = Vec::new();
        union([a.owp(), b.owp()])
            .try_for_each_increasing(|item| items.push(item))
            .await?;
        assert_eq!(
            items,
            [
                (*b"abcd", true),
                (*b"abcd", true),
                (*b"abce", true),
                (*b"abce", true),
                (*b"abff", true),
                (*b"abff", true),
                (*b"abfg", true),
                (*b"ahij", true),
                (*b"ahij", true),
                (*b"xxx1", true),
                (*b"xxx2", true),
                (*b"xxx2", true),
                (*b"xxy1", true),
                (*b"xxy1", true),
                (*b"xxy2", true),
                (*b"xxy2", true),
            ]
        );
        Ok(())
    }

    #[apply(test!)]
    async fn owp_union_bounds() -> object_rainbow::Result<()> {
        let a: AmtMap<[u8; 4], bool> = [
            (*b"abcd", true),
            (*b"abce", true),
            (*b"abff", true),
            (*b"ahij", true),
            (*b"xxx1", true),
            (*b"xxx2", true),
            (*b"xxy1", true),
            (*b"xxy2", true),
        ]
        .into_iter()
        .collect();
        let b: AmtMap<[u8; 4], bool> = [
            (*b"abcd", true),
            (*b"abce", true),
            (*b"abff", true),
            (*b"abfg", true),
            (*b"ahij", true),
            (*b"xxx2", true),
            (*b"xxy1", true),
            (*b"xxy2", true),
        ]
        .into_iter()
        .collect();
        let mut items = Vec::new();
        union([a.owp(), b.owp()])
            .with_bounds(b"abfg"..b"xxx2")
            .try_for_each_increasing(|item| items.push(item))
            .await?;
        assert_eq!(
            items,
            [
                (*b"abfg", true),
                (*b"ahij", true),
                (*b"ahij", true),
                (*b"xxx1", true),
            ]
        );
        Ok(())
    }

    #[apply(test!)]
    async fn owp_join() -> object_rainbow::Result<()> {
        let a: AmtMap<[u8; 4], bool> = [
            (*b"abcd", true),
            (*b"abce", true),
            (*b"abff", true),
            (*b"ahij", true),
            (*b"xxx1", true),
            (*b"xxx2", true),
            (*b"xxy1", true),
            (*b"xxy2", true),
        ]
        .into_iter()
        .collect();
        let b: AmtMap<[u8; 4], bool> = [
            (*b"abcd", true),
            (*b"abce", true),
            (*b"abff", true),
            (*b"abfg", true),
            (*b"ahij", true),
            (*b"xxx2", true),
            (*b"xxy1", true),
            (*b"xxy2", true),
        ]
        .into_iter()
        .collect();
        let mut items = Vec::new();
        zip(a.owp(), b.owp())
            .try_for_each_increasing(|item| items.push(item))
            .await?;
        assert_eq!(
            items,
            [
                (*b"abcd", (true, true)),
                (*b"abce", (true, true)),
                (*b"abff", (true, true)),
                (*b"ahij", (true, true)),
                (*b"xxx2", (true, true)),
                (*b"xxy1", (true, true)),
                (*b"xxy2", (true, true)),
            ]
        );
        Ok(())
    }

    #[apply(test!)]
    async fn owp_union_distinct() -> object_rainbow::Result<()> {
        let a: AmtMap<[u8; 4], bool> = [
            (*b"abcd", true),
            (*b"abce", true),
            (*b"abff", true),
            (*b"ahij", true),
            (*b"xxx1", true),
            (*b"xxx2", true),
            (*b"xxy1", true),
            (*b"xxy2", true),
        ]
        .into_iter()
        .collect();
        let b: AmtMap<[u8; 4], bool> = [
            (*b"abcd", true),
            (*b"abce", true),
            (*b"abff", true),
            (*b"abfg", true),
            (*b"ahij", true),
            (*b"xxx2", true),
            (*b"xxy1", true),
            (*b"xxy2", true),
        ]
        .into_iter()
        .collect();
        let mut items = Vec::new();
        union([a.owp(), b.owp()])
            .distinct()
            .try_for_each_increasing(|item| items.push(item))
            .await?;
        assert_eq!(
            items,
            [
                (*b"abcd", true),
                (*b"abce", true),
                (*b"abff", true),
                (*b"abfg", true),
                (*b"ahij", true),
                (*b"xxx1", true),
                (*b"xxx2", true),
                (*b"xxy1", true),
                (*b"xxy2", true),
            ]
        );
        Ok(())
    }
}
