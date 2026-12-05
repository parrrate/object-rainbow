use std::{
    collections::{BTreeMap, btree_map},
    pin::Pin,
};

use async_executor::Executor;
use flume::Sender;
use futures_channel::oneshot;
use object_rainbow::{
    FullHash, Hash, PointVisitor, SingularFetch, ToOutput, Traversible, WithHash,
};
use object_rainbow_local_map::LocalMap;

type Dependency = Box<
    dyn 'static
        + Send
        + FnOnce(Context<'_>) -> Pin<Box<dyn '_ + Send + Future<Output = object_rainbow::Result<()>>>>,
>;

enum Request {
    Dependencies {
        dependencies: BTreeMap<Hash, Dependency>,
        callback: oneshot::Sender<object_rainbow::Result<()>>,
    },
    End {
        hash: Hash,
        tags_hash: Hash,
        mangle_hash: Hash,
        topology: Vec<Hash>,
        data: Vec<u8>,
        callback: oneshot::Sender<object_rainbow::Result<()>>,
    },
}

struct Context<'r> {
    request: &'r Sender<Request>,
}

struct DependencyVisitor<'v> {
    dependencies: &'v mut BTreeMap<Hash, Dependency>,
    topology: &'v mut Vec<Hash>,
}

impl<'v> PointVisitor for DependencyVisitor<'v> {
    fn visit(&mut self, point: &(impl 'static + SingularFetch<T: Traversible> + Clone)) {
        let hash = point.hash();
        if let btree_map::Entry::Vacant(e) = self.dependencies.entry(hash) {
            let point = point.clone();
            e.insert(Box::new(move |context| {
                Box::pin(async move {
                    let object = point.fetch().await?;
                    assert_eq!(object.full_hash(), hash);
                    context.save_object(&object).await
                })
            }));
        }
        self.topology.push(point.hash());
    }
}

impl<'r> Context<'r> {
    async fn save_object(&self, object: &impl Traversible) -> object_rainbow::Result<()> {
        let mut dependencies = BTreeMap::new();
        let mut topology = Vec::new();
        object.traverse(&mut DependencyVisitor {
            dependencies: &mut dependencies,
            topology: &mut topology,
        });
        {
            let (callback, wait) = oneshot::channel();
            self.request
                .send_async(Request::Dependencies {
                    dependencies,
                    callback,
                })
                .await
                .ok();
            let Ok(r) = wait.await else {
                return Err(object_rainbow::Error::Interrupted);
            };
            r?;
        }
        {
            let (callback, wait) = oneshot::channel();
            let diff = object.diff_hashes();
            let diff_hash = diff.data_hash();
            let data = object.vec();
            let wh = WithHash {
                diff: diff_hash,
                data: &data,
            };
            let full_hash = wh.data_hash();
            self.request
                .send_async(Request::End {
                    hash: full_hash,
                    tags_hash: diff.tags,
                    mangle_hash: diff.mangle,
                    topology,
                    data,
                    callback,
                })
                .await
                .ok();
            let Ok(r) = wait.await else {
                return Err(object_rainbow::Error::Interrupted);
            };
            r?;
        }
        Ok(())
    }
}

/// Construct a [`LocalMap`] from all the objects referred to by the provided one.
pub async fn fetchall(object: &impl Traversible) -> object_rainbow::Result<LocalMap> {
    let mut map = LocalMap::new();
    {
        let mut started = BTreeMap::new();
        let (send, recv) = flume::bounded(0);
        let outer = Executor::new();
        let inner = Executor::new();
        let task =
            inner.spawn(async {
                while let Ok(request) = recv.recv_async().await {
                    match request {
                        Request::Dependencies {
                            dependencies,
                            callback,
                        } => {
                            let mut tasks = Vec::new();
                            for (hash, save) in dependencies {
                                let recv = match started.entry(hash) {
                                    btree_map::Entry::Vacant(e) => {
                                        let future = save(Context { request: &send });
                                        let (send, recv) = flume::bounded(1);
                                        let task = outer.spawn(async move {
                                            send.send_async(future.await).await.ok();
                                        });
                                        e.insert((recv, task)).0.clone()
                                    }
                                    btree_map::Entry::Occupied(e) => e.get().0.clone(),
                                };
                                tasks.push(outer.spawn(async move {
                                    recv.recv_async().await.unwrap_or(Ok(()))
                                }));
                            }
                            outer
                                .spawn(async move {
                                    for task in tasks {
                                        if let Err(e) = task.await {
                                            callback.send(Err(e)).ok();
                                            return;
                                        }
                                    }
                                    callback.send(Ok(())).ok();
                                })
                                .detach();
                        }
                        Request::End {
                            hash,
                            tags_hash,
                            mangle_hash,
                            topology,
                            data,
                            callback,
                        } => {
                            assert!(!map.contains(hash));
                            assert!(topology.iter().all(|hash| map.contains(*hash)));
                            callback
                                .send(map.insert(hash, tags_hash, mangle_hash, topology, data))
                                .ok();
                        }
                    }
                }
            });
        let _task = inner.spawn(outer.run(task));
        inner
            .run(Context { request: &send }.save_object(object))
            .await?;
    }
    assert!(map.contains(object.full_hash()));
    Ok(map)
}
