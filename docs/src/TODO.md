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
- better builtin-trait `#[derive]`s
  - `#[derive(PartialOrd)]`
  - `#[derive(Ord)]`
  - `#[derive(Default)]`
  - `#[derive(Hash)]`
  - `#[derive(Debug)]`
- collations
- Git
- Hilbert curve wrapper
- `#[derive(ListHashes)]` `#[hashes(by_topology)]`
- `#[derive(Parse)]` `#[parse(as_inline)]`
