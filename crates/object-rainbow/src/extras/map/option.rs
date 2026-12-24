use super::{compose::Compose, fmap::FMap, item::Item0};

pub type OptionMap<M> = Compose<FMap<M>, Item0>;
