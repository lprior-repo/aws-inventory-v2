# Retained fleet target configurations (backlog #27, target half)

Source pin: `9510bf0874fe4be2d7c1e8935efb0324b6e0b1c1`. Distinct from the fleet source-cell lookup (keyed by profile and region) and the credential-value expiry/refresh cache. The model uses symbolic configuration epochs, never credentials or a live provider.

| Action | Source correspondence and bound |
| --- | --- |
| `Input` | `crates/fleet/src/runner.rs:317–330` admits only the registered plan target object in this shard. `crates/fleet-core/src/plan.rs:110–128,153–157` assigns then indexes the account-sorted unique ordinal. `runner.rs:115–118` and `runner/credentials.rs:33–46` size the retained prefix; `credentials.rs:55–65` uses that ordinal or bypasses retention. Model has one retained and one unretained target in a fixed plan. No cross-plan identity guarantee is inferred from ordinal alone. |
| `Start` | `credentials.rs:58–65,74–110`: one owner initializes a retained Tokio OnceCell, or an unretained caller initializes independently. The event abstracts successful source lookup into the role-option sampling step. Role construction validates options and times out the builder in `crates/aws/src/model_credentials/roles.rs:51–87`. |
| `Failure` | Source/environment/configuration errors propagate via `?`/typed mapping at `credentials.rs:59–64,80,90–110`; failure or future drop during OnceCell initialization leaves that cell empty. No ongoing role load is presumed to be cancelled merely because its caller token is set; cancellation is sampled separately in source refresh logic, and this action abstracts dropped futures. |
| `Success`, `Hit` | `credentials.rs:57–71` installs/clones role configuration only, then constructs a per-call `TargetCredentials` holding the shared runner tracker and that invocation's cloned cancellation token. `credentials.rs:191–207` later uses those wrapper fields for uncached resolution; this model does not cover resolution or cached-token delivery. |
| `Rotate` | A symbolic change to role configuration inputs consulted by `credentials.rs:90–96`. Successful retained configuration has no invalidation here; a hit reuses the first success, while unretained invocations call `load_target` again. This is a lifetime assumption, not a recommendation to mutate process environment. |

Two caller identities conservatively allow overlapping target acquisition. The production account lease may restrict scheduling further; neither lease behavior nor continuously responsive cancellation is claimed. No SDK calls, timeout fairness, actual environment changes, source-cache eviction, STS credential values, or Rust refinement proof. `freshness.cfg` is an expected reachability check on symbolic configuration lifetime, not a vulnerability or runtime test.

TLC 1.8.0, SHA-256 `28db9aefb82351b746c3d87cfab58a9c82ae704ebcc9ee7544b79e68462d6f1b`, one worker:
- `good.cfg`: 472 distinct states, single initializer, caller wrapper and retained binding pass.
- `wrapper.cfg`: intentional wrong-wrapper mutant violates `CallerWrapper` at 142 distinct states.
- `freshness.cfg`: diagnostic `ObserveNoOldConfig` fails as intended at 227 distinct states after the symbolic input changes and a cache hit sees the retained input epoch.
