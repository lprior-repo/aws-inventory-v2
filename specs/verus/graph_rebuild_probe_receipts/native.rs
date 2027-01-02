use futures_util::{StreamExt, TryStreamExt, stream};
use std::future::Future;
use std::io::Write as _;

#[derive(Debug)]
enum EntryError {
    Read,
    Project,
}
mod inventory {
    pub struct ProjectionResource {
        pub key: u32,
    }
}
use inventory::ProjectionResource;
#[derive(Clone, Copy)]
struct RebuildPass;
trait GraphBackend {}
impl GraphBackend for () {}
trait ProjectionSnapshotRead {
    async fn resources(
        &mut self,
        after: Option<u32>,
        limit: u16,
    ) -> Result<Vec<ProjectionResource>, EntryError>;
    fn apply(&mut self, page: Vec<ProjectionResource>) -> Result<(), EntryError>;
}
async fn project_resources<G: GraphBackend>(
    snapshot: &mut impl ProjectionSnapshotRead,
    _client: &G,
    page: Vec<ProjectionResource>,
    _limit: u16,
    _pass: RebuildPass,
) -> Result<(), EntryError> {
    snapshot.apply(page)
}

include!("budget.rs");
include!("exact.rs");

#[derive(Default)]
struct Fixture {
    full: usize,
    kind: usize,
    calls: usize,
    probes: usize,
    attempts: usize,
    rows: usize,
}
impl ProjectionSnapshotRead for Fixture {
    async fn resources(
        &mut self,
        after: Option<u32>,
        limit: u16,
    ) -> Result<Vec<ProjectionResource>, EntryError> {
        let index = self.calls;
        assert!(index <= self.full);
        assert_eq!(
            after,
            if index == 0 {
                None
            } else {
                Some(u32::try_from(index * 2).unwrap())
            }
        );
        self.calls += 1;
        let probe = index == MAX_REBUILD_PAGES;
        assert_eq!(limit, if probe { 1 } else { 2 });
        self.probes += usize::from(probe);
        if index == self.full && self.kind == 2 {
            return Err(EntryError::Read);
        }
        let count = if index < self.full {
            2
        } else {
            usize::from(self.kind % 2 == 1)
        };
        Ok((1..=count)
            .map(|i| ProjectionResource {
                key: u32::try_from(index * 2 + i).unwrap(),
            })
            .collect())
    }
    fn apply(&mut self, page: Vec<ProjectionResource>) -> Result<(), EntryError> {
        self.attempts += 1;
        if self.calls > self.full && self.kind == 3 {
            return Err(EntryError::Project);
        }
        self.rows += page.len();
        Ok(())
    }
}

fn main() {
    let cases: Vec<_> = if MAX_REBUILD_PAGES == 2 {
        (0..=2)
            .flat_map(|f| (0..(if f == 2 { 3 } else { 4 })).map(move |k| (f, k)))
            .collect()
    } else {
        [MAX_REBUILD_PAGES - 1, MAX_REBUILD_PAGES]
            .into_iter()
            .flat_map(|f| (0..(if f == MAX_REBUILD_PAGES { 3 } else { 4 })).map(move |k| (f, k)))
            .collect()
    };
    for (full, kind) in cases {
        let mut fixture = Fixture {
            full,
            kind,
            ..Fixture::default()
        };
        let outcome = {
            let mut run = std::pin::pin!(rebuild_resources(&mut fixture, &(), 2, RebuildPass));
            match run
                .as_mut()
                .poll(&mut std::task::Context::from_waker(std::task::Waker::noop()))
            {
                std::task::Poll::Ready(Ok(true)) => 0,
                std::task::Poll::Ready(Ok(false)) => 1,
                std::task::Poll::Ready(Err(EntryError::Read)) => 2,
                std::task::Poll::Ready(Err(EntryError::Project)) => 3,
                std::task::Poll::Pending => panic!("ready controls unexpectedly pending"),
            }
        };
        if let Err(error) = writeln!(
            std::io::stdout().lock(),
            "{MAX_REBUILD_PAGES},{full},{kind},{},{},{},{},{outcome}",
            fixture.calls,
            fixture.probes,
            fixture.attempts,
            fixture.rows
        ) {
            panic!("failed printing to stdout: {error}");
        }
    }
}
