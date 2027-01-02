use futures_util::Stream;
use std::io::Write as _;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::task::{Context, Poll, Waker};

mod inventory {
    pub type ProjectionTag = usize;
}
use inventory::ProjectionTag;

#[derive(Debug, PartialEq)]
enum StoreError {
    Invalid(&'static str),
}
#[derive(Debug, PartialEq)]
enum EntryError {
    Store(StoreError),
}

struct ResourceKey;
struct Page {
    tags: Vec<ProjectionTag>,
    next: Option<usize>,
}
trait ProjectionSnapshotRead {
    async fn tags_for(
        &mut self,
        key: &ResourceKey,
        cursor: Option<usize>,
        limit: u16,
    ) -> Result<Page, StoreError>;
}

include!("budget.rs");
mod tag_pages;

struct Source<'a> {
    calls: &'a AtomicUsize,
    pages: usize,
}
impl ProjectionSnapshotRead for Source<'_> {
    async fn tags_for(
        &mut self,
        _: &ResourceKey,
        cursor: Option<usize>,
        limit: u16,
    ) -> Result<Page, StoreError> {
        let index = self.calls.fetch_add(1, Ordering::Relaxed);
        if limit != 1 || cursor != index.checked_sub(1) || index >= self.pages {
            return Err(StoreError::Invalid("unexpected query or cursor"));
        }
        Ok(Page {
            tags: vec![index],
            next: (index + 1 < self.pages).then_some(index),
        })
    }
}
fn run(needed: usize) {
    let calls = AtomicUsize::new(0);
    let mut source = Source {
        calls: &calls,
        pages: needed,
    };
    let mut pages = std::pin::pin!(tag_pages::pages(&mut source, &ResourceKey, 1));
    let mut cx = Context::from_waker(Waker::noop());
    let mut emitted = 0;
    let mut outcome = "ok";
    while let Some(poll) = match pages.as_mut().poll_next(&mut cx) {
        Poll::Ready(None) => None,
        poll => Some(poll),
    } {
        match poll {
            Poll::Ready(Some(Ok(tags))) if tags.as_slice() == [emitted] => emitted += 1,
            Poll::Ready(Some(Err(EntryError::Store(StoreError::Invalid(
                "projection tag page bound exceeded",
            ))))) => {
                outcome = "bound";
                break;
            }
            other => panic!("unexpected stream output: {other:?}"),
        }
        assert!(emitted <= needed, "unexpected extra yield");
    }
    if let Err(error) = writeln!(
        std::io::stdout().lock(),
        "{MAX_REBUILD_PAGES},{needed},{},{emitted},{outcome}",
        calls.load(Ordering::Relaxed)
    ) {
        panic!("failed printing to stdout: {error}");
    }
}

fn main() {
    if MAX_REBUILD_PAGES == 10_000 {
        for needed in [9_999, 10_000, 10_001] {
            run(needed);
        }
    } else {
        for needed in 1..=4 {
            run(needed);
        }
    }
}
