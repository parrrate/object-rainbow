use crate::map_extra::{Compose, FMap, Item0};

pub type OptionMap<M> = Compose<FMap<M>, Item0>;
