# Source-to-TLA+ bridge: loaded TSV byte cap

This check binds one production decision, not the complete UI state machine.
The production expression in `crates/cmdb-ui/src/workflows.rs`,
`export_loaded_tsv_bounded`, is
`s.len().saturating_add(line.len()) > max_bytes`. It breaks before appending the
next complete serialized UTF-8 row. The model's `Prefix` calls `RejectLine` on
the same projected condition: `lineBytes > left` with
`left = max_bytes - current_bytes`. The model's trace mode prints this value
from the branch that chooses whether to copy the row, not from a second formula.

## Verification boundaries

- The test extracts the unique guard from the **current working-tree** source
  function and pins that function body; it fails closed if the source moves or
  changes. It compiles the extracted expression with real Rust strings of the
  lengths that actually reach the TLA+ branch. Exact equality of both the input
  sets and outputs checks both directions for this finite projection.
- Verus receives the same extracted guard, not a separately hand-copied
  condition. Its length adapters return the two unsigned byte lengths.
  It proves the arithmetic for all representable lengths under
  `current_bytes <= max_bytes < usize::MAX`; the real caller uses 2,097,152.
  Exceeding the cap, including addition that would saturate, rejects the row.
- The normal model cap (6) does not reach equality. An exact-fill profile
  (cap 5) reaches current 3 plus line 2. Mutating the extracted Rust guard
  from > to >= must differ **exactly** on the reached exact-fill decision and
  must fail the Verus postcondition. A failed build or unrelated verifier error
  does not count.
- This does not prove serialization, how actual rows reach the helper,
  accepted/rejected worker replies, aliasing, optional panel feedback, OS
  clipboard delivery, or that all Rust executions can be replayed as TLA
  transitions. Symbolic model byte budgets are scaled checking fixtures, not
  real arithmetical inputs to the shipping UI.

## Repeat locally

Use official TLC 1.8.0, Verus 0.2026.12.06.d8ac11a with Rust 1.100.1 for
verification, and the repository-pinned Rust toolchain for the native replay.
Set `TLA2TOOLS_JAR` to the official JAR and `VERUS_BIN` to the official
binary (or a local wrapper setting the Verus toolchain). Then run
`moon run aws-inventory:formal-tsv-byte-guard`. No simulated pass or download
silently substitutes for a missing tool.

| Fixture | TLC distinct states | Projected guard decisions |
| --- | ---: | ---: |
| Normal cap | 864 | 4 |
| Exact-fill cap | 864 | 4 |

All 8 decisions agreed in both directions; Verus verified the ordinary guard
and rejected the inclusive mutant. The output records hashes of the exact
source, model, configs and generated proof.
