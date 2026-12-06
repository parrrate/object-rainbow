# planned for inclusion

Alisa Feistel maintains this list for herself, please do NOT treat this as an invitation for PRs.

- `NonZero<i*>` niches
- LEB128
- IPLD storage
- encrypted IPLD storage
- `Ipld`
- `{Hamt,Trie}{Map,Set}: FromIterator`
- auto-inlining wrapper
- generic `Trie` algorithms
- type as value (clarify?)
- subtries
  - `Amt`
  - `Trie`
- `#[derive(FromSized)]`
- `hybrid-array`
- `Immutable` point
  - we want `Default` here
- fetch chain
  - consistency error cascade
- `tokio_util::codec`
- fixed-size reverse parse-ahead
- externally defined (de)serialisation
- length-first comparison for length-prefixed
- better builtin-trait `#[derive]`s
  - `#[derive(PartialEq)]`
  - `#[derive(Eq)]`
  - `#[derive(PartialOrd)]`
  - `#[derive(Ord)]`
  - `#[derive(Default)]`
  - `#[derive(Hash)]`
  - `#[derive(Clone)]`
  - `#[derive(Copy)]`
  - `#[derive(Debug)]`
- collations
- Git
