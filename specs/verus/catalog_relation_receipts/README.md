# Catalog shape relation receipts

Scope: the final relation-validation boundary in inventory-core at
`4dab443bcd953d2a62a06a56b15ee74096411831`. This is not a complete
catalog, codec, index, startup, or Rust-to-TLA+ refinement proof.

## Source mappings and boundaries

- `catalog/views.rs:254–273` invokes `Shape::new` (shape.rs:45–74) then
  the shape validator. These fixtures give it canonical structurally valid
  records, a valid name, an in-range kind and no earlier shape/member error.
  The optional nested wire values are valid map containers with an invalid
  member-wire field, so earlier nested value-constraint validation does not
  consume those failures.
- `catalog/views/shape/validation.rs:102–128` first reads Element, MapKey and
  MapValue, in that order. Each is absent, a valid prelude link (-1), a
  noninteger field error, or a positive link outside a one-shape catalog.
  TLA+ stages 1–3 and the Verus adapter reflect this order. The fixtures
  collapse both failed target/code and final kind-cardinality rejection to
  their actual shared `CatalogError::Reference` receipt.
- `validation.rs:106–108` applies nested member-typed checks in element,
  key, value order. TLA+ stages 4–6 pair with the three Rust calls to
  `catalog/views/wire/validation.rs:19–27`. The fixture uses malformed
  JsonName, MemberXmlName and TimestampFormat fields respectively, chosen
  so each first fault is separately visible.
- `validation.rs:109–115` is TLA+ stage 7: list needs only element, map
  needs only key and value, and the selected noncontainer kind
  (structure with zero members) needs none. Stage 8 emits the projected
  result and stutters. The first-fault oracle separately chooses the least
  failed reference index, then the least failed nested wire index, then the
  shape-kind presence contract.
- The executable Verus adapter accepts these same three kind codes and
  four receipt classifications after projection. It proves priority and
  acceptance for all values in that declared input domain; the checked
  compiled executable emits each projected receipt. It does not execute or
  verify the Rust decoder, `Fields`, `target`, read offsets, allocation or
  code outside this adapter. The separate actual native test evaluates both
  unchanged `Service::open` and the pre-index `Service::open_scanned`
  oracle, comparing exact acceptance or error text.

All three paths match **exactly 1,536 input → typed receipt pairs in both
directions**. The runner rejects missing, extra and duplicate input keys.
TLC reaches 4,584 distinct and 6,120 generated states. Advancing presence
before links or wire before reference checks violates the TLC receipt
invariant. Moving only the first exact Rust wire check ahead of references
fails against the original scanned oracle (JsonName versus MapValue);
the corresponding Verus adapter mutation violates its postcondition.
There is no production-source change.

## Run

Use Python 3.11+, Java, Rust 1.100.0 for native tests, official TLC 1.8.0,
and official Linux x86-64 Verus release 0.2026.12.06.d8ac11a set up with its
separate Rust 1.100.1 toolchain. The runner verifies the key tool binaries
and audited source bytes. It builds an isolated copy of the exact
inventory-core module tree, deriving package/dependency declarations from
the repository, and verifies all 51 reduced resolved identities (version,
source and checksum) against the repository lock before the test.
The negative mutation is applied only in the isolated copy. Nothing is
written into the checkout. Cargo runs offline; prefill the locked dependencies before running
this proof if the native cache is cold.

```sh
TLC_JAR=/absolute/path/to/tla2tools.jar \
VERUS_BIN=/absolute/path/to/verus \
VERUS_RUSTUP_HOME=/absolute/path/to/isolated-rustup-home \
PYTHONOPTIMIZE=1 python3 specs/verus/catalog_relation_receipts/run.py
```
