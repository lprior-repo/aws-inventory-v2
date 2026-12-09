# AWS model-credentials cache: TLA+ model

Model of the credential cache and its refresh/resolve protocol:

- `crates/aws/src/model_credentials/cache.rs` (Cache, Cached, read, publish, fresh)
- `crates/aws/src/model_credentials.rs` (resolve, refresh, fetch, semaphores, cancellation)
- `crates/aws/src/model_credentials/options.rs` (option bounds, used for parameter choice)
- `crates/aws/src/model_credentials/error.rs` (Failure capture/replay)

Files:

| File | Purpose |
|---|---|
| `CredentialsCache.tla` | Spec (module `CredentialsCache`) |
| `CredentialsCache.cfg` | Main config: 2 callers, MaxWaiters 1 (refresh lock never contended, see Coverage), safety + liveness. **Passes.** |
| `CredentialsCache_Waiters2.cfg` | Same as main with MaxWaiters 2: real lock contention, coalesced hits. Safety + liveness. **Passes.** |
| `CredentialsCache_SkewLag.cfg` | Local wall clock may lag provider clock by 2 ticks, `refresh_before_expiry` = 1 tick. **Violates `NoExpiredServe`.** |
| `CredentialsCache_FinishWindow.cfg` | Diagnostic invariant `FinishWindow`. **Violates, as expected.** |
| `run_A.log`, `run_D_waiters2.log`, `run_B_skewlag.log`, `run_C_finishwindow.log` | Raw TLC output |

Run: `tlc CredentialsCache.tla CredentialsCache.cfg` (or pass one of the other cfgs as the second argument).

## Time and clocks

- `m` is true monotonic time, ticks `0..MaxT`. `Tick` advances it.
- Local wall clock is `Wall == m + skew - SkewBase`. `Jump` changes `skew` (budget `MaxJumps`). This covers both forward and backward wall-clock jumps, before or after a fetch.
- `m` is also the AWS clock. Provider expiries (`Exps`) are on that same tick scale, and AWS-side validity is "true time `m` < expiry", which is what `NoExpiredServe` checks. Local lag behind AWS is `-(skew - SkewBase)`.

## States

Cache (`cache` record, `st` field):

| State | Fields | Source |
|---|---|---|
| `Empty` | none | `State::Empty` (cache.rs:89-91) |
| `Ready` | `exp`, `refM` (monotonic refresh_at), `wallRef` (expiry - refresh_before, or NOEXP) | `State::Ready(Cached)` (cache.rs:92), `Cached` (cache.rs:21-25) |
| `Failed` | `fkind` (replayed error kind), `retryAt` | `State::Failed` (cache.rs:93-96) |

Per-caller phase `pc[c]`: `Idle`, `Waiting` (holds an admission permit, waits for the refresh permit), `Fetching` (holds admission + refresh permit, provider call in flight), `Finishing` (refresh returned Ok, second `try_cached` pending), plus `res[c]` for the last result.

Globals: `holder` (refresh permit, 0 = free), `servedExpired` (ghost: credentials handed out at or after their true expiry).

## Transitions

| Action | From -> To | Trigger / guard | Effect | Source |
|---|---|---|---|---|
| `Start(c)` | Idle -> Idle / Waiting | caller calls `resolve` | `Hit`: return Served. `Err`: return cached failure. `Miss`: admission try_acquire; if full, `Busy`; else set deadline = now + resolve_timeout and wait | model_credentials.rs:117-123, 141-149; cache.rs:100-116 |
| `Acquire(c)` | Waiting -> Finishing / Idle / Fetching | refresh permit free and `m < deadline` | Re-read cache under the permit: `Hit` (another refresher published) -> Finishing; `Err` (Failed in backoff) -> replay error; `Miss` -> take permit, fetch | model_credentials.rs:150-161 |
| `LockTimeout(c)` | Waiting -> Idle | `m >= deadline` while waiting | `Timeout`. No publish. | model_credentials.rs:150-152 |
| `ProviderReturn(c)` | Fetching -> Finishing / Idle | `m < deadline`; nondeterministic outcome | Provider error -> publish `Failed(Provider)`; BadCreds -> `Failed(InvalidCreds)`; expiry `e` with `e - RB > wall` -> publish `Ready` (refM = m + (e - RB - wall)); otherwise -> publish `Failed(Expired)`. Releases permit. | model_credentials.rs:170-177, 163-167; cache.rs:28-62 (Cached::new), 118-145 (publish), error.rs:122-150 |
| `FetchTimeout(c)` | Fetching -> Idle | `m >= deadline` during provider call | publish `Failed(Timeout)` (timeout is stored, backoff applies). Releases permit. | model_credentials.rs:171-174, 162-167 |
| `Finish(c)` | Finishing -> Idle | always enabled | second `try_cached`: `Hit` -> Served; `Err` -> cached error; `Miss` -> `Expired` | model_credentials.rs:117-122 |
| `CancelWaiting(c)` | Waiting -> Idle | future dropped while awaiting the refresh lock | Permits released, no state change | async drop (model_credentials.rs:150). No direct test; tests.rs:80-100 covers cancellation during the provider call only |
| `CancelFetching(c)` | Fetching -> Idle | future dropped during provider call | Permits released, nothing published | tests.rs:80-100 |
| `Tick` | m -> m+1 | `m < MaxT` | | (model clock) |
| `Jump` | skew -> skew' | `jumps < MaxJumps` | wall-clock jump | tests.rs:189-233 (wall-clock test; see Finding 1 for what it does and does not isolate) |

Read semantics (`Lookup`): `Hit` iff `Ready && m < refM && (wallRef = NOEXP || wall < wallRef)` (cache.rs:64-66, 110); `Err` iff `Failed && m < retryAt` (cache.rs:111-113); otherwise `Miss` (cache.rs:114).

## Invariants and properties

Checked in `CredentialsCache.cfg`:

- `TypeOK`
- `NoExpiredServe`: `~servedExpired`. Credentials are never handed out at or after their true expiry.
- `SingleRefresh`: at most one caller is `Fetching`.
- `LockConsistency`: `pc[c] = Fetching <=> holder = c`.
- `AdmissionBound`: callers in `Waiting`/`Fetching` never exceed `MaxWaiters`.
- `NoFetchInBackoff`: no provider call is in progress while a `Failed` entry is still within `retryAt`.
- `Progress` (temporal, weak fairness on `Tick` and on each caller's steps): every `Waiting`/`Fetching`/`Finishing` resolve eventually returns to `Idle`.

Diagnostic (expected to fail): `FinishWindow` (every caller in `Finishing` still finds the cache fresh).

## TLC results

| Config | Result | Distinct states | Notes |
|---|---|---|---|
| `CredentialsCache.cfg` | **No error found** (safety + `Progress`) | 1,362,983 distinct, 5,221,980 generated, depth 21, ~4 min (2 workers) | Callers {1,2}, MaxWaiters 1, MaxOps 2, MaxT 6, ResolveTO 2, Backoff 1, RB 1, NonExpTTL 3, Skews {0,1,2} (SkewBase 1, i.e. lag in {-1,0,1}), MaxJumps 1, Exps {2,4,NOEXP}, NOEXP 1000. Refresh lock never contended (see Coverage limit). |
| `CredentialsCache_Waiters2.cfg` | **No error found** (safety + `Progress`) | 2,015,501 distinct, 8,567,350 generated, depth 21, ~9 min (2 workers) | Same as main with MaxWaiters 2. Contention reachable (scratch probe with a copy of the spec: `pc = Waiting => holder = 0` is violated, so a waiter and a refresher coexist). |
| `CredentialsCache_SkewLag.cfg` | **`NoExpiredServe` violated** (counterexample 7 states) | stops early: 3,796 distinct in the final run (1,838 and 3,316 in earlier runs; count depends on worker scheduling) | Same, but Skews {0..3} with SkewBase 2 (lag in {-2..1}, lag 2 > RB 1). See Finding 1. |
| `CredentialsCache_FinishWindow.cfg` | `FinishWindow` violated (trace depth 5) | stops early: 457 distinct in the final run | Expected. Shows the window in Finding 2. |

Model-checked with 2 callers, not 3. A 3-caller run exceeded 19.8M distinct states in about 2 minutes and was stopped (reported by the author; the log is not in this directory and the run was not repeated in review).

Coverage limit of `CredentialsCache.cfg`: with `MaxWaiters = 1`, admission (`Waiting` + `Fetching`) holds at most one caller, so no caller can be `Waiting` while another holds the refresh lock. The lock is therefore never contended, `SingleRefresh` and `LockConsistency` cannot be violated there, and the concurrent-waiter path (`Acquire` blocked by `holder`, `LockTimeout` with a holder) is unreachable. The coalesced-hit path (`Acquire` -> `Hit` because another refresher published) is also unreachable with one slot, since publishing requires `Fetching`. The only way to reach `Acquire` -> `Hit` with one slot is a backward wall jump while waiting. `CredentialsCache_Waiters2.cfg` (`MaxWaiters = 2`) exercises real contention; see Review.

## Findings

**1. Potential bug (design assumption): expiry safety depends on local clock accuracy vs. `refresh_before_expiry`.** (severity: low to medium, depends on deployment)

The refresh deadline is computed from the local wall clock at fetch time: `ttl = (expiry - refresh_before) - wall_now`, `refresh_at = mono_now + ttl` (cache.rs:36-56). If local wall time lags the provider's clock by more than `refresh_before_expiry`, the cache serves credentials after they have expired on the AWS side.

Counterexample (`CredentialsCache_SkewLag.cfg`): at m=2 with local clock 2 ticks behind, the provider returns `exp=2`. Wall reading is 0, `wallRef = 1`, `refM = 3`. At m=2, `Finish` serves the entry, and AWS time 2 is the expiry.

Relevant bounds: the only check on `refresh_before_expiry` is `<= 900s` (options.rs:32); there is no lower bound, so `0` is accepted. The default is 60s (options.rs:20). The monotonic bound does not protect against a lag at fetch time, because `refresh_at` is derived from the same skewed wall reading: with lag `L` and margin `RB`, `refM` lands at `expiry + L - RB`, so the entry is served past expiry whenever `L > RB`. With `RB = 0` any lag of one tick or more violates (checked with a scratch config, RB 0 and lag 1, see Review).

Wall jumps after the fetch are handled as follows. A forward jump makes `wall >= wallRef`, so the entry is refetched early. A backward jump cannot extend the lifetime, because `refM` is fixed at fetch time and the monotonic check still applies. The `wall_clock_moves_in_either_direction` test (tests.rs:189-233) checks both directions, but its backward-jump case also has the monotonic deadline expired, so it does not isolate the backward case.

Possible mitigations: document and enforce a minimum refresh margin relative to expected clock error; or size the refresh margin from provider-supplied expiry only after validating local clock sanity.

**2. Low severity: `resolve` can return a spurious `Expired` error after a successful refresh.** (model: `FinishWindow`)

After `refresh()` publishes a `Ready` entry, `resolve` re-reads the cache (model_credentials.rs:121-122). The entry is only admitted when its freshness window is non-empty (`ttl >= 1 tick`, cache.rs:44-49), so the re-read can miss only if that window closes before the re-read: time passes between publish and re-read, or the wall clock moves forward. In the Rust code there is no `.await` between publish and re-read, so this needs real elapsed time (e.g. preemption) and an expiry very close to `refresh_before`. When it happens the caller gets `Expired`. The entry is not marked `Failed`, so the next call refetches. No safety property is violated. The fix would be to return the just-fetched `Cached.raw` from `refresh()` rather than re-reading. Impact is negligible with default options (60s margin), but the window is real.

**3. Verified (no violation):** with local clock error within `refresh_before_expiry`, `NoExpiredServe`, `SingleRefresh`, `LockConsistency`, `AdmissionBound`, and `NoFetchInBackoff` all hold in `CredentialsCache.cfg` and `CredentialsCache_Waiters2.cfg`, and `Progress` holds under weak fairness. This includes wall-clock jumps after the fetch, cancellation at both await points, and timeouts. `SingleRefresh` and `LockConsistency` are only non-trivial in `Waiters2` (see Coverage limit above).

## Simplifications

- Time is in integer ticks. `Wall = m + skew - SkewBase` with no drift.
- AWS's clock is modelled as true time `m`. Provider expiry choices are a small set.
- `min(86400)` TTL cap and `configuration_timeout` (only applies in `load`, not the cache) are omitted.
- Deadline instant: the model makes the deadline strict (`m < dl` for success, `m >= dl` for timeout). If `timeout_at` polls its inner future before checking the timer, as I believe tokio does, then a provider or lock that becomes ready exactly at the deadline would succeed in Rust. I could not check this in the sandbox (no tokio source in the local cargo registry), so this is an unverified assumption. It is the only known strictness in the deadline handling.
- `try_acquire` (Start) and the first poll of `refresh.acquire()` (Acquire) are separate steps in the model. Rust has no `await` between them, so the model adds Tick interleavings there. This is a superset and does not affect the safety results.
- `fallback_on_interrupt` and `provide_credentials` (model_credentials.rs:180-204) serve from the cache under the same `Hit` guard as `Start`, so they add no states. The fleet wrapper `TargetCredentials` (crates/fleet/src/runner/credentials.rs:192-206) adds its own `credential_refresh` tracker gate before calling `resolve`. That gate is outside this model.
- Error kinds are a finite set; the message text, `Failure::error` replay details, and `is_retryable` semantics are abstracted.
- `publish` returning `CacheUnavailable` on checked-add overflow (cache.rs:134-137) is not modelled.
- Roles (`roles.rs`), the sweep feature, and the `Mode` test provider are not modelled.
- Caller ops are bounded (`MaxOps`); `CHECK_DEADLOCK` is off because the bounded clock and finite ops produce a terminal stuttering state.

## Review

Reviewed 2026-12-08 against the Rust source (cache.rs, model_credentials.rs, options.rs, error.rs, tests.rs, tests/provider.rs, roles.rs).

What was verified:
- Every action's citation and guard against the Rust code. Guards match: `Fresh` uses `m < refM` and `wall < expiry - RB`; `ValidExp` (`e - RB > Wall`) matches `checked_sub` plus `duration_since(...).filter(!is_zero)`; `refM = m + (e - RB - Wall)` matches `refresh_at = mono + ttl`; `Busy` at `try_acquire` on admission; deadline `now + resolve_timeout` set before `timeout_at`; the re-check read under the permit; `Finish` maps `Miss` to `Expired`.
- The `Failed` replay (`Failure::capture`/`error`) maps `Timeout`, `Expired`, `InvalidCredentials` one-to-one. `Provider` keeps only `retryable`, abstracted as `Provider`.
- No missing code transition was found for the modelled paths. The `Finishing` state is not cancellable in Rust (no await), and the model does not allow cancellation there either.
- Non-vacuity, partially checked: the logs show `Fetching`, `Finishing`, and `Ready` states in traces, and `Waiters2` shows real contention (two admitted callers, one waiting on the lock held by the other). I did not instrument reachability for every state, so `Failed`-state invariants are checked only through the paths the model generates.

What was changed:
- `CredentialsCache.tla` header (lines 7-16): `Wall == m + skew` was missing `- SkewBase`, and "provider expiries are wall-clock ticks" was ambiguous. Now the spec says `m` is also the AWS clock and `Exps` are on that scale. Added modelling notes (Start/Acquire split, MaxWaiters 1 coverage). Line ~31 comment on `Exps` updated. Line ~212 comment on `CancelWaiting` no longer says "admission", and notes it has no direct test. These are comment-only edits.
- `CredentialsCache_Waiters2.cfg` (new): main config with `MaxWaiters = 2`. The main config (`MaxWaiters = 1`) never contends the refresh lock: any `Waiting` caller excludes any `Fetching` caller because both are admitted, so the `SingleRefresh`/`LockConsistency` checks and the coalesced-hit (`Acquire` -> `Hit`) path cannot be exercised there. The old README said the two-caller config covered "concurrent-waiter, coalesced-hit" paths; that was wrong. A scratch probe confirmed contention is reachable with `MaxWaiters = 2`.
- README: Files table, time semantics (AWS clock = `m`), `CancelWaiting` citation (no direct test; tests.rs:80-100 is CancelFetching), `Jump` citation (tests.rs:189-233), the wall-jump paragraph in Finding 1 (the old "only backward wall jumps are covered" was wrong: forward jumps are caught by the wall check, backward jumps cannot extend lifetime because `refM` is fixed, and the test's backward case has the monotonic bound expired), the `validate` wording, the Finding 2 window description (old "less than one tick of life" was wrong: `ttl >= 1` is enforced, and in Rust there is no await between publish and re-read), the tokio deadline claim (now marked unverified: no tokio source offline), the Simplifications list (Start/Acquire split, `provide_credentials`/`fallback_on_interrupt` add no states, fleet `TargetCredentials` gate outside the model), the TLC table, and the coverage paragraph.
- Deleted `CredentialsCache_TTrace_*` files left in this directory by violation runs.

Verification of D13 and D14 (see Findings 1 and 2):
- D13 confirmed. `Cached::new` derives the refresh deadline from the local wall clock (cache.rs:36-56). `validate` rejects only `refresh_before_expiry > 900s` (options.rs:32), so `0` is accepted. The default is 60s (options.rs:20). Scratch runs (copies of the cfg in the scratchpad, not kept in this directory): `RB = 0` with lag 1 (`Skews {1,2}`, SkewBase 2) violates `NoExpiredServe` at depth 7, and `RB = 0` with lag up to 2 also violates. The formula `refM = expiry + L - RB` explains it.
- D14 confirmed, with low severity. `resolve` re-reads the cache at model_credentials.rs:121-122 and returns `Expired` on `Miss`. The model reaches it (`FinishWindow`). In Rust, the window needs real time to pass between publish and re-read, since there is no await in between. Default-option impact is negligible. No safety property is affected.

Final TLC results (2 workers, spec as in this directory; logs regenerated in this review):

| Config | Result | Distinct / generated | Depth |
|---|---|---|---|
| `CredentialsCache.cfg` | No error found (all invariants + `Progress`) | 1,362,983 / 5,221,980 | 21 |
| `CredentialsCache_Waiters2.cfg` | No error found (all invariants + `Progress`) | 2,015,501 / 8,567,350 | 21 |
| `CredentialsCache_SkewLag.cfg` | `NoExpiredServe` violated (counterexample 7 states) | stops early, 3,796 distinct (varies by run) | 7 |
| `CredentialsCache_FinishWindow.cfg` | `FinishWindow` violated (diagnostic, expected) | stops early, 457 distinct | 5 |

`sany CredentialsCache.tla` exits 0.

Confidence: high on the Rust-to-model mapping and the corrected claims, since each action was checked against cited lines. Medium on the tokio poll-order assumption (not verifiable offline). The counts for the error configs are not stable across runs.
