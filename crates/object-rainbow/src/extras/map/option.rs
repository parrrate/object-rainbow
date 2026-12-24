use crate::map_extra::FMap;

use super::{compose::Compose, item::Item0};

pub type OptionMap<M> = Compose<FMap<M>, Item0>;
