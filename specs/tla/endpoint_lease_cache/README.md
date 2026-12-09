# Sweep endpoint lease cache

BACKLOG item 33 is **queued**, not listed as owner modelling. This is a one-key
model of the positive discovery lease cache, not a model of the separate
known-absent memo, or the SDK discovery-client initialization protocol in item 23.
Pinned Rust source is `9510bf0874fe4be2d7c1e8935efb0324b6e0b1c1`.

| Model transition | Rust source and meaning |
| --- | --- |
| Init | `crates/sweep/src/execution/collection.rs:267–275` and `collection/fleet.rs:23–32` allocate a fresh context-local cache. One modeled key stands for service/account/signing-region (`discovery.rs:105–115`). |
| Sample, Hit, Miss | `discovery.rs:28–35,73–91`: snapshot monotonic time before lookup; compare strictly to that exact sample inside the mutex, not a new sample obtained with the lock. Regional or other non-discovered routes bypass this state machine (78–83). |
| Dispatch | `discovery.rs:92,117–133,156–180`: each miss starts its own discovery path after releasing the read lock. No pending entry or late cache recheck. The model counts discovery-path entries, not AWS requests, retries, or completions. |
| Validated or Failed | `discovery.rs:92–94,182–202` and `discovery/lease.rs:4–66`. Discovery or lease extraction can fail before mutation. The model abstracts the validated URL and bounded TTL, rather than modeling URL policy, individual response rows, or transport. |
| Publish or Failed | `discovery.rs:36–59,94–102`: checked expiry uses the original pre-lookup sample; failure to represent expiry falls through error with no mutation; successful insertion replaces the key under the lock, followed by the direct return of that validated value. No fresh clock reading or competing-insert check between these two operations. |
| Cancel | External drop while awaiting a lookup lock, discovery, or insertion lock can leave the resolver without publication or returned value; it does not make a claim about remote work already sent. The dispatch phase also represents suspension in the miss path before discovery enters its modeled request. |
| Tick | Environment-provided monotonic advance. Clock and TTL use finite logical ticks, not real time; no timing or scheduling fairness claim. |

Source blob IDs: `discovery.rs` 69d404b89e0b6eafd7ff71c3e7066042d1ff0580;
`discovery/lease.rs` 00900acfa2e0d4f3e7414c0926e43c083cdd0d09;
`collection.rs` e47f0f01ead00233dddad4fadb96b31a2a11a68d;
`collection/fleet.rs` 4eb59c21c21a188fb2bd56607bd606181f4a89e5.
The one-key abstraction omits map-wide pruning and earliest-expiry eviction at
256 keys (46–56), restarts beyond the initial empty cache, repeated invocation
per client, the separate known-absent protocol (`availability.rs:31–76` and
`page.rs:145–156,182–207,255–273`), request preparation, transport and runtime
refinement. `owner`, `born` and `delivered` are ghost metadata; no production
struct additions are proposed.

## TLC evidence

Use official TLC v1.8.0
(`28db9aefb82351b746c3d87cfab58a9c82ae704ebcc9ee7544b79e68462d6f1b`).
From this directory, run each config via
`java -cp "$TLC_JAR" tlc2.TLC -workers 1 -config FILE.cfg EndpointLeaseCache`.

- `EndpointLeaseCache.cfg`: **1,791 distinct states**, pass. Cache hits use
  the sampled freshness guard, direct publication requires an abstract validated
  response with positive bounded TTL anchored to that sample, and failure or
  cancellation does not create a successful return.
- `concurrent.cfg`: **277 distinct states** before the intentional invariant
  failure. Both callers can miss the same key and enter discovery concurrently.
- `expired.cfg`: **243 distinct states** before the intentional invariant
  failure. A valid fresh discovery result can return at the calculated expiry;
  the abstract clock advanced since the pre-request sample. This is not a claim
  that the actual endpoint stopped answering.
- `overwrite.cfg`: **1,459 distinct states** before the intentional invariant
  failure. A caller sampled first can publish last and replace a second caller's
  more recently sampled lease. This is a feasible modeled schedule, not an
  observed DNS/routing failure.

Negative configurations are deliberate reachability controls, not required
runtime policies. Within the model, same-key dispatch coalescing or a
finish-time freshness/overwrite policy would require separate design and
native testing. No production code change, remote service request or formal
Rust refinement was exercised here.
