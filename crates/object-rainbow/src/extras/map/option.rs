use crate::map_extra::{Compose, FMap};

use super::item::Item0;

pub type OptionMap<M> = Compose<FMap<M>, Item0>;
