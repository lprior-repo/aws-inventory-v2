#![allow(async_fn_in_trait)]
use std::{
    cell::RefCell,
    future::Future,
    io::Write as _,
    task::{Context, Poll, Waker},
};
#[derive(Clone, Debug, PartialEq, Eq)]
struct ResourceKey(u8);
struct PendingProjection {
    key: Option<ResourceKey>,
    deleted: bool,
    revision: u64,
}
struct ProjectionAck(ResourceKey, u64);
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ProjectionError {
    InvalidConfiguration,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum EntryError {
    Projection(ProjectionError),
    Store(StoreError),
    Graph,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum StoreError {
    Begin,
    Read,
    Finish,
    Ack,
}
impl From<StoreError> for EntryError {
    fn from(e: StoreError) -> Self {
        Self::Store(e)
    }
}
fn entry_graph_error(_: ()) -> EntryError {
    EntryError::Graph
}
impl ProjectionAck {
    fn new(key: ResourceKey, rev: u64) -> Result<Self, EntryError> {
        if rev == 0 {
            Err(EntryError::Projection(
                ProjectionError::InvalidConfiguration,
            ))
        } else {
            Ok(Self(key, rev))
        }
    }
}
trait ProjectionStore {
    async fn begin_projection_snapshot(&self) -> Result<Snapshot<'_>, StoreError>;
    async fn ack_projection(&self, ack: ProjectionAck) -> Result<u64, StoreError>;
}
trait GraphBackend {
    async fn delete_node(&self, key: &ResourceKey) -> Result<(), ()>;
    async fn upsert_node(&self, _: &()) -> Result<(), ()> {
        unreachable!("resource present is outside deletion model")
    }
    async fn clear_tags(&self, _: &ResourceKey) -> Result<(), ()> {
        unreachable!("resource present is outside deletion model")
    }
}
fn node_row(_: ()) {}
async fn project_tags(
    _: &mut Snapshot<'_>,
    _: &impl GraphBackend,
    _: &ResourceKey,
    _: u16,
) -> Result<(), EntryError> {
    unreachable!("outside scope")
}
async fn deliver_incident_edges(
    _: &mut Snapshot<'_>,
    _: &impl GraphBackend,
    _: &ResourceKey,
    _: u16,
) -> Result<(), EntryError> {
    unreachable!("outside scope")
}
include!("extracted.inc");
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Event {
    Begin,
    Read,
    Finish,
    Delete,
    Ack,
}
use Event::*;
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum DeleteResult {
    Confirmed,
    Failed,
    AppliedUnconfirmed,
}
use DeleteResult::*;
#[derive(Clone, Copy, Debug)]
enum AckResult {
    Zero,
    One,
    Failed,
}
struct Adapter {
    fault: Option<StoreError>,
    delete: DeleteResult,
    ack: AckResult,
    trace: RefCell<Vec<Event>>,
}
struct Snapshot<'a>(&'a Adapter);
impl Adapter {
    fn check(&self, event: Event, error: StoreError) -> Result<(), StoreError> {
        self.trace.borrow_mut().push(event);
        if self.fault == Some(error) {
            Err(error)
        } else {
            Ok(())
        }
    }
}
impl ProjectionStore for Adapter {
    async fn begin_projection_snapshot(&self) -> Result<Snapshot<'_>, StoreError> {
        self.check(Begin, StoreError::Begin)?;
        Ok(Snapshot(self))
    }
    async fn ack_projection(&self, ack: ProjectionAck) -> Result<u64, StoreError> {
        assert_eq!(ack.0, ResourceKey(42));
        assert_eq!(ack.1, 9);
        self.trace.borrow_mut().push(Ack);
        match self.ack {
            AckResult::Zero => Ok(0),
            AckResult::One => Ok(1),
            AckResult::Failed => Err(StoreError::Ack),
        }
    }
}
impl Snapshot<'_> {
    async fn resource(&mut self, key: &ResourceKey) -> Result<Option<()>, StoreError> {
        assert_eq!(*key, ResourceKey(42));
        self.0.check(Read, StoreError::Read)?;
        Ok(None)
    }
    async fn finish(self) -> Result<(), StoreError> {
        self.0.check(Finish, StoreError::Finish)
    }
}
impl GraphBackend for Adapter {
    async fn delete_node(&self, key: &ResourceKey) -> Result<(), ()> {
        assert_eq!(*key, ResourceKey(42));
        self.trace.borrow_mut().push(Delete);
        match self.delete {
            Confirmed => Ok(()),
            Failed | AppliedUnconfirmed => Err(()),
        }
    }
}
fn immediate<T>(f: impl Future<Output = T>) -> T {
    let mut f = std::pin::pin!(f);
    match f.as_mut().poll(&mut Context::from_waker(Waker::noop())) {
        Poll::Ready(r) => r,
        Poll::Pending => panic!("scripted ports must never suspend"),
    }
}
#[derive(Clone, Copy)]
struct DeleteCase {
    deleted: bool,
    fault: Option<StoreError>,
    delete: DeleteResult,
    ack: AckResult,
}

fn run_case(case: DeleteCase) {
    let DeleteCase {
        deleted,
        fault,
        delete,
        ack,
    } = case;
    let adapter = Adapter {
        fault,
        delete,
        ack,
        trace: RefCell::default(),
    };
    let result = immediate(deliver_entry(
        &adapter,
        &adapter,
        &PendingProjection {
            key: Some(ResourceKey(42)),
            deleted,
            revision: 9,
        },
        16,
    ));
    let (events, result_expected): (&[Event], _) = match (deleted, fault, delete, ack) {
        (false, Some(StoreError::Begin), _, _) => {
            (&[Begin], Err(EntryError::Store(StoreError::Begin)))
        }
        (false, Some(StoreError::Read), _, _) => {
            (&[Begin, Read], Err(EntryError::Store(StoreError::Read)))
        }
        (false, Some(StoreError::Finish), _, _) => (
            &[Begin, Read, Finish],
            Err(EntryError::Store(StoreError::Finish)),
        ),
        (_, _, Confirmed, ack) => {
            let events = if deleted {
                &[Delete, Ack][..]
            } else {
                &[Begin, Read, Finish, Delete, Ack][..]
            };
            (
                events,
                match ack {
                    AckResult::Zero => Ok(0),
                    AckResult::One => Ok(1),
                    AckResult::Failed => Err(EntryError::Store(StoreError::Ack)),
                },
            )
        }
        _ => (
            if deleted {
                &[Delete][..]
            } else {
                &[Begin, Read, Finish, Delete][..]
            },
            Err(EntryError::Graph),
        ),
    };
    assert_eq!(adapter.trace.into_inner(), events);
    assert_eq!(result, result_expected);
}

fn run_delete_cases(case: DeleteCase) -> usize {
    let mut cases = 0;
    for delete in [Confirmed, Failed, AppliedUnconfirmed] {
        for ack in [AckResult::Zero, AckResult::One, AckResult::Failed] {
            run_case(DeleteCase {
                delete,
                ack,
                ..case
            });
            cases += 1;
        }
    }
    cases
}

fn run_fault_cases(deleted: bool) -> usize {
    let mut cases = 0;
    for fault in [
        None,
        Some(StoreError::Begin),
        Some(StoreError::Read),
        Some(StoreError::Finish),
    ] {
        cases += run_delete_cases(DeleteCase {
            deleted,
            fault,
            delete: Confirmed,
            ack: AckResult::Zero,
        });
    }
    cases
}

fn main() {
    let mut cases = 0;
    for deleted in [true, false] {
        cases += run_fault_cases(deleted);
    }
    if let Err(error) = writeln!(
        std::io::stdout().lock(),
        "{cases} scripted combinations passed; production async bodies compiled byte-exact"
    ) {
        panic!("failed printing to stdout: {error}");
    }
}
