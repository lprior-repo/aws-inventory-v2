# Lock-owned catalog compare receipt

Pinned main: `81e736a3376f11e06fa77967969cee9bdac4772c`. This is a
bridge for [the existing single-file publication specification](../../tla/catalog_file_publication/README.md), not a second implementation or a runtime change.

The TLC driver *extends* that module and calls its `Compare(w)` action. It
starts with a lock already owned and enumerates the 32 projected comparison
inputs: two writer payloads, four snapshot values, and four current values.
This deliberately includes tuple combinations that are not reachable in the
two-writer run; it checks the transition on that whole finite input domain.
TLC explores 256 distinct states (including variation in the idle writer's
snapshot). No additional alternate comparison logic is used on that side.

Native runs compile the exact shared `publish.rs` on Rust 1.100.0. The driver
uses original snapshot/size helper bodies from `fields.rs` and supplies the
error container and fixture plumbing. For every input it installs an
independent Linux temporary file (or leaves it missing), runs the original
`publish_bytes`, and checks result, resulting bytes and temporary cleanup.
A successful call is projected as unchanged vs. renamed by observing whether
the file retains its original inode. A present empty file is distinct from
missing. Production error payload projection checks the `RegistryChanged`
path and unchanged destination bytes. The adapter assumes regular files, no
competing noncooperating writer, no unrelated I/O or cleanup failure, and
all values within the size bound.

| Input comparison | Production receipt | TLC phase | Verus tag |
|---|---|---|---|
| Fresh reread differs from original | `RegistryChanged` before byte equality | Changed | 0 |
| Fresh reread equals original, desired equals original | Success; inode retained | Unchanged | 1 |
| Fresh reread equals original, desired differs | Success; exact desired bytes and new inode | Written (successful write projects through rename) | 2 |

The compiled Verus function proves the three outcome equivalences for all
representable projected byte tags, then emits the same 32 tuples. The runner
requires equality of the full tuple sets in both directions. Deliberately
placing desired-equality first makes Rust return an unexpected success, makes
the actual TLA action violate `UnchangedOnlyAfterMatchingSnapshot`, and
fails the Verus postcondition. There is no universal refinement of Rust
bytes or filesystem effects, no real lock-race/scheduling proof, and no
power-loss, multiple-file or flush durability claim.

Run `moon run :formal-catalog-compare-receipt` with Java, pinned TLC 1.8.0,
Verus 0.2026.12.06.d8ac11a and the isolated Verus Rust 1.100.1 installation:
`TLA2TOOLS_JAR`, `VERUS_BIN` (direct binary), and `VERUS_RUSTUP_HOME`.
