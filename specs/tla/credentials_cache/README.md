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
| `CredentialsCache.cfg` | Main config: 2 callers, safety + liveness. **Passes.** |
| `CredentialsCache_SkewLag.cfg` | Local wall clock may lag provider clock by 2 ticks, `refresh_before_expiry` = 1 tick. **Violates `NoExpiredServe`.** |
| `CredentialsCache_FinishWindow.cfg` | Diagnostic invariant `FinishWindow`. **Violates, as expected.** |
| `run_A.log`, `run_B_skewlag.log`, `run_C_finishwindow.log` | Raw TLC output |

Run: `tlc CredentialsCache.tla CredentialsCache.cfg` (or pass one of the other cfgs as the second argument).

## Time and clocks

- `m` is true monotonic time, ticks `0..MaxT`. `Tick` advances it.
- Local wall clock is `Wall == m + skew - SkewBase`. `Jump` changes `skew` (budget `MaxJumps`). This covers both forward and backward wall-clock jumps, before or after a fetch.
- Provider expiries (`Exps`) are wall-clock ticks. AWS-side validity is "true time `m` < expiry", which is what `NoExpiredServe` checks.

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
| `CancelWaiting(c)` | Waiting -> Idle | future dropped while awaiting permit | Permits released, no state change | async drop; tests.rs:80-100 |
| `CancelFetching(c)` | Fetching -> Idle | future dropped during provider call | Permits released, nothing published | tests.rs:80-100 |
| `Tick` | m -> m+1 | `m < MaxT` | | (model clock) |
| `Jump` | skew -> skew' | `jumps < MaxJumps` | wall-clock jump | tests.rs:190-233 (wall-clock behaviour the tests cover) |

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
| `CredentialsCache.cfg` | **No error found** (safety + `Progress`) | 1,362,983 distinct, 5,221,980 generated, depth 21, ~2 min | Callers {1,2}, MaxWaiters 1, MaxOps 2, MaxT 6, ResolveTO 2, Backoff 1, RB 1, NonExpTTL 3, Skews {-1,0,1} (SkewBase 1), MaxJumps 1, Exps {2,4,NOEXP} |
| `CredentialsCache_SkewLag.cfg` | **`NoExpiredServe` violated** (depth 7, 1,838 distinct) | | Same, but Skews {-2..1} (lag up to 2 > RB 1). See finding 1. |
| `CredentialsCache_FinishWindow.cfg` | `FinishWindow` violated (depth 5) | | Expected. Shows the window in finding 2. |

Model-checked with 2 callers, not 3. A 3-caller run exceeded 19.8M distinct states in about 2 minutes and was stopped. Two callers with one admission slot still cover the concurrent-waiter, coalesced-hit, `Busy`, and cancellation paths.

## Findings

**1. Potential bug (design assumption): expiry safety depends on local clock accuracy vs. `refresh_before_expiry`.** (severity: low to medium, depends on deployment)

The refresh deadline is computed from the local wall clock at fetch time: `ttl = (expiry - refresh_before) - wall_now`, `refresh_at = mono_now + ttl` (cache.rs:36-56). If local wall time lags the provider's clock by more than `refresh_before_expiry`, the cache serves credentials after they have expired on the AWS side.

Counterexample (`CredentialsCache_SkewLag.cfg`): at m=2 with local clock 2 ticks behind, the provider returns `exp=2`. Wall reading is 0, `wallRef = 1`, `refM = 3`. At m=2, `Finish` serves the entry, and AWS time 2 is the expiry.

Relevant bounds: `CredentialCacheOptions::validate` checks only `refresh_before_expiry <= 900s` (options.rs:32). Zero is accepted, so with `refresh_before_expiry = 0` any local lag at all produces this. The default is 60s (options.rs:20). The monotonic bound does not protect against this, because it is derived from the same skewed wall reading. Only backward wall jumps after the fetch are covered, and the `wall_clock_moves_in_either_direction` test covers that case.

Possible mitigations: document and enforce a minimum refresh margin relative to expected clock error; or size the refresh margin from provider-supplied expiry only after validating local clock sanity.

**2. Low severity: `resolve` can return a spurious `Expired` error after a successful refresh.** (model: `FinishWindow`)

After `refresh()` publishes a `Ready` entry, `resolve` re-reads the cache (model_credentials.rs:117-122). If the entry has aged out in between (e.g. the provider returned credentials with less than one tick of life left beyond `refresh_before`), the caller gets `Expired`. The entry is not marked `Failed`, so the next call refetches. No safety property is violated. The fix would be to return the just-fetched `Cached.raw` from `refresh()` rather than re-reading. Impact is likely negligible with default options (60s margin), but the window is real.

**3. Verified (no violation):** with local clock error within `refresh_before_expiry`, `NoExpiredServe`, `SingleRefresh`, `LockConsistency`, `AdmissionBound`, and `NoFetchInBackoff` all hold, and `Progress` holds under weak fairness. This includes wall-clock jumps in either direction after the fetch, cancellation at both await points, and timeouts.

## Simplifications

- Time is in integer ticks. `Wall = m + skew - SkewBase` with no drift.
- AWS's clock is modelled as true time `m`. Provider expiry choices are a small set.
- `min(86400)` TTL cap and `configuration_timeout` (only applies in `load`, not the cache) are omitted.
- Tokio `timeout_at` polls its inner future first, so a provider that completes at the exact deadline instant could succeed. The model makes the deadline strict (`m < dl` for success, `m >= dl` for timeout).
- Error kinds are a finite set; the message text, `Failure::error` replay details, and `is_retryable` semantics are abstracted.
- `publish` returning `CacheUnavailable` on checked-add overflow (cache.rs:134-137) is not modelled.
- Roles (`roles.rs`), the sweep feature, and the `Mode` test provider are not modelled.
- Caller ops are bounded (`MaxOps`); `CHECK_DEADLOCK` is off because the bounded clock and finite ops produce a terminal stuttering state.
