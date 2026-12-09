# Tag-endpoint multi-page accumulation (TLA+)

Model of the multi-page tag accumulation with coverage and crash-resume.

Files:
- `TagAccumulation.tla`: the spec. Each action cites the source file:line it models.
- `TagAccumulation.cfg`: TLC configuration (invariants and one temporal property).

Run: `export TLC_WORKERS=2; sany TagAccumulation.tla; tlc TagAccumulation.tla TagAccumulation.cfg`

Source:
- `crates/sweep/src/execution/page/tag_endpoint.rs` (prepare_page 26-47, finish 49-68, owner 95-107)
- `crates/sweep/src/execution/page/tag_endpoint/accumulation.rs` (whole file)
- `crates/sweep/src/execution/page/tag_endpoint/children.rs` (not modelled: child-work fan-out; it does not change the accumulation)
- `crates/engine/src/inventory/postgres/commit/tags.rs` (LOAD 10-39, FINISH 64-72, persist 48-60, selected 170-180)
- `crates/sweep/src/execution/page/settlement.rs` (finish_error 3-44)
- schema CHECK on `tag_observations.coverage`: `crates/engine/src/inventory/postgres/schema/shared.rs:21`

## Bounds

3 pages, keys {k1, k2}, values {v1, v2}, up to 2 crashes, 2 owner digests (own / other).
Page responses are chosen lazily on first fetch and then fixed, so a re-fetch after a crash sees the same data.

## States

| State | Meaning |
|---|---|
| `Running(pg, acc)` | Accumulating; `acc` is the in-memory Accumulation (accumulation.rs:10-14). |
| `Crashed` | Process lost; volatile `acc` is gone; `token` is the durable checkpoint or a foreign token. |
| `Done` | Terminal observation emitted and written to the store. |
| `Error` | Conflict, or owner mismatch on restore. Terminal for the run. |

Durable state: `ckpt` (pending snapshot: owner digest, sorted pairs, missing flag, next page), `store` (tag_observations row), `obs`.

## Transitions

| From | To | Trigger | Source (file:line) |
|---|---|---|---|
| (init) | Running(1, fresh) | start with no token | accumulation.rs:19-22 (restore None) |
| Running | Running | Fetch: page response fixed on first fetch | page.rs:250-270 execute_page; tag_endpoint.rs:36 validate_completion |
| Running | Running | ProcMore: append, missing \|= incomplete, checkpoint, Partial observation in same commit (pg < N) | accumulation.rs:48-61, 54, 130-147, 73-86; tag_endpoint.rs:49-68; inventory.rs:124-135 (PageCommit: next_token + tags); tags.rs:48-60, 174 |
| Running | Done | ProcTerminal: append, terminal observation, store write (pg = N) | tag_endpoint.rs:49-50; accumulation.rs:63-71; tags.rs:174, 20-28 |
| Running | Error | ProcConflict: same key, different value, no checkpoint | accumulation.rs:130-137 (merge_tag), 48-61; tag_endpoint.rs:39; settlement.rs:9-44 (generic error becomes StoredOutcome::Failed) |
| Running | Crashed | Crash: volatile state lost, token := durable ckpt or foreign | page.rs:488 (next_token is the durable cursor) |
| Crashed | Running(1, fresh) | ResumeFresh: no token | accumulation.rs:19-23 |
| Crashed | Running(token.next, token) | ResumeOwned: token owner = parent digest | accumulation.rs:17-31, 116-159; tag_endpoint.rs:35-39; page.rs:234 decode_cursor |
| Crashed | Error | ResumeRejected: token owner != parent digest | accumulation.rs:107-114 (validate_owner); tag_endpoint.rs:95-106 owner() |
| Done / Error | (stutter) | Terminated | n/a |

## Invariants and properties

| Name | Kind | Statement |
|---|---|---|
| TypeOK | invariant | Variables have the declared shapes. |
| Inv_OwnerMatch | invariant | A running accumulation always belongs to the trusted parent. |
| Inv_CkptOwner | invariant | Every durable checkpoint is owned by the parent. |
| Inv_AccRefinesPrefix | invariant | While running, `acc.tags` is the union of processed pages and `acc.missing` is the OR of their incompleteness. |
| Inv_CompleteOnlyIfAllComplete | invariant | `Complete` terminal observation implies every page was Complete. |
| Inv_NoConflictInDone | invariant | `Done` implies no pair of pages conflicts on a key. |
| Inv_ResultEqualsNoCrash | invariant | `Done` observation equals the crash-free reference result over the same fixed responses. |
| Inv_StoreMatches | invariant | After `Done`, the store row agrees with the terminal observation. |
| MissingMonotone | temporal `[][...]_vars` | The durable `missing` flag never goes from true to false. |

The "no conflicting value without error" requirement is covered by Inv_NoConflictInDone (done state) together with the conflict guard in ProcConflict/ProcMore/ProcTerminal. "Resume only if owner digest matches" is covered by Inv_OwnerMatch and Inv_CkptOwner.

## TLC results

Main spec (`TagAccumulation.cfg`, 2 workers):

```
Model checking completed. No error has been found.
169652 states generated, 96569 distinct states found, 0 states left on queue.
The depth of the complete state graph search is 11.
```

Parse: `sany TagAccumulation.tla` reports no errors.

Non-vacuity (in a scratch copy, since deleted): each mutant was checked with the same .cfg.

| Mutation | Result |
|---|---|
| ResumeOwned accepts any owner (drop `token.owner = Owner`) | Inv_OwnerMatch violated |
| missing forgets earlier pages (`acc.missing \/` removed) | Inv_AccRefinesPrefix violated |
| only the durable checkpoint's missing flag is overwritten | MissingMonotone violated |
| Complete ignores missing (`IF terminal THEN "Complete"`) | Inv_CompleteOnlyIfAllComplete violated |
| conflicts merged silently (both guards removed) | Inv_AccRefinesPrefix violated |

Reachability probes (each a negated statement that TLC should violate, which proves the path is reachable): Done after a crash, Error after a crash, Done with Partial, Done with Unobserved, Error with a real conflict, Error without a conflict (owner rejection), Running after resume with missing set. All seven were violated, so all these paths are reachable.

## Findings

- No invariant violation. Within the modelled behaviour, the accumulation, restore, owner check, and coverage function match the spec.
- No potential bug is established by the model. The items below are observations and open questions.
- Conflict path: a generic error (including the conflict) maps to `StoredOutcome::Failed` (settlement.rs:9-44), so the stale pending snapshot is not resumed by this path. The model treats Error as terminal. I did not verify `finalize` or whether a later sweep could ever resume that cursor.
- Semantic question, not model-checked: `Complete` means "union across pages", not a point-in-time snapshot. A tag removed between pages 1 and 3 of one sweep (or across a crash) is kept, because the union has no per-page identity. Conversely, a tag value that changes between pages fails the whole sweep via the conflict error. Whether the AWS tag endpoint can return a moving view under pagination is unverified.
- Intermediate pages write coverage `partial` into tag_observations (LOAD upsert, tags.rs:20-28). A resource that was Complete in an earlier sweep is therefore downgraded mid-sweep. That looks intended (the row reflects the current sweep), but it is worth knowing.

## Simplifications

- Crashes happen only between page commits. Each page commit (checkpoint or terminal observation, tags included) is atomic, as PageCommit suggests (inventory.rs:124-135).
- The size bounds are abstracted: MAX_CHECKPOINT = 64 KiB (accumulation.rs:8, 80-84) and MAX_RESOURCE_TAGS = 100 are not checked. With 2 keys the tag bound cannot be reached.
- The max_pages cap (page.rs:126, cursor.rs:67) and the partial cursor are not modelled; the run always reaches the terminal page N.
- Child fan-out (children.rs) is omitted.
- Responses are fixed per run (replay consistency). Data drift between attempts is not modelled.
- Store: one row, resource assumed present, no `shadowed` / observed_at ordering (single sweep). FINISH (tags.rs:64-72), which writes `failed` on error, is not modelled, so after Error the store keeps its last intermediate coverage.
- The coverage value `Failed` is never produced by the accumulation and is not modelled.
- Inv_ResultEqualsNoCrash compares the run against a pure reference (PrefixTags / Observe) built from the same operators as the actions. It checks crash/resume bookkeeping, not the merge logic itself.
