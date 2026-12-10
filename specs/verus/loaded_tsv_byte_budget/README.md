# Loaded TSV byte cap

This check binds the whole-row admission decision in
`crates/cmdb-ui/src/workflows.rs` to its actual implementation in
`workflows/loaded_tsv_byte_budget.rs`. The serializer breaks instead of
appending a complete serialized UTF-8 row if the helper rejects it. TLC's
`Prefix` prints the rejection bit from the branch that controls whether
a row is copied.

The native driver imports the same source file as the live serializer, and
compares its rejection bit against all reached TLC rows in both directions.
Verus verifies the contract on that actual helper file with
`inventory_verus`. The exact-fill control changes the helper's final
comparison from inclusive to strict; it must fail the Verus postcondition
and differ exactly on the reached fill `(3, 2, 5)`. A compiler failure,
unrelated verifier result, or vacuous native mismatch does not pass.

The in-source arithmetic contract preserves saturating addition, including
the `usize::MAX` cap. This does not prove serialization, UI event handling,
or OS clipboard behavior. The finite TLC byte caps are verification fixtures,
not production limits.

| Fixture | TLC distinct states | Projected guard decisions |
| --- | ---: | ---: |
| Normal cap | 864 | 4 |
| Exact-fill cap | 864 | 4 |

Run `moon run aws-inventory:formal-tsv-byte-guard` with native Rust 1.100.0,
official TLC 1.8.0 (`TLA2TOOLS_JAR`), official Verus 0.2026.12.06.d8ac11a
(`VERUS_BIN`), and its Rust 1.100.1 toolchain (`VERUS_RUSTUP_HOME`).
The driver prints the exact source, model and config hashes, and never
downloads or emulates a missing tool.

The same Moon gate checks the shipping helper and its strict-cap mutant with
pinned Flux nightly 2026-11-23. Set `FLUX_SYSROOT` and `FLUX_RUSTUP_HOME`
in addition to the TLC and Verus variables; the runner rejects mismatched
Flux release checksums. This claim is byte admission, not clipboard delivery.
