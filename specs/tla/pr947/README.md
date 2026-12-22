# CLI bounded input and map collection

`CommandBounds.tla` models the byte-admission predicate in `src/command_bounds.rs` as used by `src/iac_command.rs`, plus bounded map edge collection in `src/map_command.rs`. `Submit` represents an input length check; `Append` represents one edge batch; `Recover` models continuing with a new input after rejection.

`Pr947.cfg` checks that admitted input and collection states stay within the bound, oversized input and excess batches are rejected, and rejection does not leave stale accepted state. The `.expect-violation.cfg` files are negative controls for reaching a boundary-accepted input, an over-limit parse, an over-budget append, and clean recovery. Expected TLC diagnostics are registered in `witnesses.tsv`.

Validation lane command: `scripts/verify-tla.sh specs/tla/pr947`.
