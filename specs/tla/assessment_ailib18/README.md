# ACM certificate inventory-pack model

`InventoryPacksAILIB18.tla` models the offline certificate query-pack boundary over a finite, two-account fixture. Its transitions represent running the five prepared questions, loss and recovery of scope coverage, reordering the input identities, and repeating one identity. `coverage` admits results only when both fixture scopes are complete; rejection clears the publication result. Result identities are deduplicated before aggregation, and every published answer is checked against the fixture's exact rows.

Run the bounded model with `scripts/verify-tla.sh specs/tla/assessment_ailib18`. The ordinary config checks safety invariants; each `.expect-violation.cfg` is an intentional reachability probe registered in this directory's `witnesses.tsv`.
