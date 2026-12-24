use macro_rules_attribute::apply;
use object_rainbow::{
    ascii::AsciiSplit,
    extras::{
        map::{
            compose::Compose, flatten::Flatten, fmap::FMap, identity::Identity,
            unique_sorted::UniqueSorted,
        },
        tuple::{cross::OneCrossN, map::Map1, swap::Swap},
    },
    zero_terminated::Zt,
};
use object_rainbow_amt::{AmtMap, AmtSet};
use object_rainbow_apply::{
    Apply, FromIter, Parallel, Sequential,
    remap::{MappedToSet, ToSet},
};
use smol_macros::main;
use ulid::Ulid;

type WordSearch = Sequential<
    Sequential<Parallel<AmtMap<Ulid, Zt<String>>, Identity>, MappedToSet<ToSet>>,
    Sequential<
        FromIter<
            Sequential<
                Compose<
                    Map1<
                        Compose<
                            Compose<Map1<Compose<AsciiSplit, UniqueSorted>>, OneCrossN>,
                            FMap<Swap>,
                        >,
                    >,
                    OneCrossN,
                >,
                FromIter<Parallel<AmtSet<(Zt<String>, Ulid)>, Identity>>,
            >,
        >,
        Flatten,
    >,
>;

#[apply(main!)]
async fn main() -> object_rainbow::Result<()> {
    let mut history = WordSearch::default();
    let id = Ulid::generate();
    let x = history.apply((Some("a b a".parse()?), id)).await?;
    for (a, (b, (c, d))) in x {
        println!("{} {} {c} {d}", a.is_none(), b.is_none());
    }
    for key in ["a", "b"] {
        assert!(
            history
                .second()
                .first()
                .0
                .second()
                .0
                .second()
                .0
                .contains(&(key.parse()?, id))
                .await?,
        );
    }
    println!();
    let x = history.apply((Some("a b c".parse()?), id)).await?;
    for (a, (b, (c, d))) in x {
        println!("{} {} {c} {d}", a.is_none(), b.is_none());
    }
    Ok(())
}
