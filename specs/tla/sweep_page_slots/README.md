# Sweep page reservations

`SharedSweep` gives all account workers one semaphore. In
`crates/sweep/src/execution/shared.rs`, `reserve` acquires one permit, tries
to extend the reservation and waits at most 10 ms to coalesce up to 16.
`draining.rs::claim` reserves before calling the store. It splits out
one permit per lease and releases unused capacity. The admission code
keeps the permit through settlement or transfers it on page advance.
Cancellation drops in-flight work and releases owned leases.

The model bounds the store to three leases, two workers, one page
advance per worker and requests of at most three. It abstracts the
coalescing timer as a timeout action. It checks conservation, admission
bounds, lock ownership, permit return and cancellation drain. Cross-account
cancellation has a [separate model](../fleet_page_admission/).

| Configuration | Assumption | TLC result |
|---|---|---|
| SweepPageSlots | Three slots and strong lock fairness | 2,110,271 distinct states, passed |
| SweepPageSlots_C2 | Two slots and strong lock fairness | 388,342 distinct states, passed |
| SweepPageSlots_WF | Three slots and weak lock fairness | Counterexample to `PermitsReturned` |

Under weak fairness another worker can take the lock each time it
becomes available. A waiter may retain its reservation indefinitely.
The liveness result therefore depends on fair lock service. The model
does not establish a latency bound or prove fairness of PostgreSQL.
