use std::{
    cell::RefCell,
    future::Future,
    io::Write as _,
    task::{Context, Poll, Waker},
};
#[derive(Clone, Debug, PartialEq, Eq)]
struct FleetLease {
    account: u8,
    owner: u8,
    epoch: u8,
    contract_hash: [u8; 32],
    lease_until_ms: i64,
}
impl FleetLease {
    fn account(&self) -> &u8 {
        &self.account
    }
}
#[derive(Clone, Debug)]
struct State {
    now: i64,
    current: Option<FleetLease>,
}
#[derive(Debug)]
enum StoreError {
    FleetLeaseLost,
    Invalid(&'static str),
}
struct PgStore {
    pool: sqlx::PgPool,
}
mod sqlx {
    use super::*;
    pub struct PgPool {
        pub state: State,
        pub writes: RefCell<Vec<FleetLease>>,
    }
    impl PgPool {
        pub async fn begin(&self) -> Result<Transaction<'_>, StoreError> {
            Ok(Transaction {
                pool: self,
                pending: None,
            })
        }
    }
}
struct Transaction<'a> {
    pool: &'a sqlx::PgPool,
    pending: Option<FleetLease>,
}
impl Transaction<'_> {
    async fn commit(self) -> Result<(), StoreError> {
        if let Some(w) = self.pending {
            self.pool.writes.borrow_mut().push(w)
        }
        Ok(())
    }
}
include!("exact.rs");
fn run<F: Future>(f: F) -> F::Output {
    let mut c = Context::from_waker(Waker::noop());
    let mut f = std::pin::pin!(f);
    match f.as_mut().poll(&mut c) {
        Poll::Ready(x) => x,
        Poll::Pending => panic!("unexpected async effect in adapter"),
    }
}
#[derive(Clone, Copy)]
struct LeaseCase {
    action: u8,
    phase: usize,
    until: i64,
    a: bool,
    o: bool,
    e: bool,
    c: bool,
    cached: i64,
}

fn emit(args: std::fmt::Arguments<'_>) {
    if let Err(error) = writeln!(std::io::stdout().lock(), "{args}") {
        panic!("failed printing to stdout: {error}");
    }
}

fn emit_case(case: LeaseCase) {
    let LeaseCase {
        action,
        phase,
        until,
        a,
        o,
        e,
        c,
        cached,
    } = case;
    let cur = FleetLease {
        account: 1,
        owner: 1,
        epoch: 1,
        contract_hash: [1; 32],
        lease_until_ms: until,
    };
    let expected = FleetLease {
        account: u8::from(a),
        owner: u8::from(o),
        epoch: u8::from(e),
        contract_hash: [u8::from(c); 32],
        lease_until_ms: cached,
    };
    let store = PgStore {
        pool: sqlx::PgPool {
            state: State {
                now: 70000,
                current: (phase != 0).then_some(cur),
            },
            writes: RefCell::new(vec![]),
        },
    };
    let ret = if action == 0 {
        run(store.release_fleet(&expected)).map(|_| None)
    } else {
        run(renew(&store.pool, &expected, 30000)).map(Some)
    };
    let writes = store.pool.writes.borrow();
    for write in writes.iter() {
        let mut stable = write.clone();
        stable.lease_until_ms = until;
        assert_eq!(
            stable,
            FleetLease {
                account: 1,
                owner: 1,
                epoch: 1,
                contract_hash: [1; 32],
                lease_until_ms: until
            }
        );
    }
    let (code, deadline) = match (ret, writes.as_slice()) {
        (Err(StoreError::FleetLeaseLost), []) => (0, until),
        (Ok(None), []) => (1, until),
        (Ok(None), [w]) => (2, w.lease_until_ms),
        (Ok(Some(r)), [w]) if r == *w => (3, w.lease_until_ms),
        (Err(StoreError::Invalid(s)), _) => {
            panic!("unexpected invalid: {s}")
        }
        x => panic!("unexpected receipt: {x:?}"),
    };
    emit(format_args!(
        "{action},{phase},{a},{o},{e},{c},{cached},{code},{deadline}"
    ));
}

fn emit_cached(case: LeaseCase) {
    for cached in [69999, 110001] {
        emit_case(LeaseCase { cached, ..case });
    }
}

fn emit_epoch(case: LeaseCase, e: bool) {
    for c in [false, true] {
        emit_cached(LeaseCase {
            e,
            c,
            cached: 0,
            ..case
        });
    }
}

fn emit_flags(case: LeaseCase) {
    for e in [false, true] {
        emit_epoch(case, e);
    }
}

fn emit_access(case: LeaseCase) {
    for a in [false, true] {
        for o in [false, true] {
            emit_flags(LeaseCase {
                a,
                o,
                e: false,
                c: false,
                cached: 0,
                ..case
            });
        }
    }
}

fn main() {
    for action in 0..2 {
        for (phase, until) in [0, 0, 69999, 70000, 70001, 110000].into_iter().enumerate() {
            emit_access(LeaseCase {
                action,
                phase,
                until,
                a: false,
                o: false,
                e: false,
                c: false,
                cached: 0,
            });
        }
    }
}
