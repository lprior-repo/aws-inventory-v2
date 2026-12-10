use std::{
    cell::RefCell,
    future::{Future, pending},
};
use tokio::time::{Duration, Instant, timeout_at};
use tokio_util::sync::CancellationToken;
mod native {
    pub use super::NativeReadError;
}

#[derive(Debug, Clone, Copy)]
pub enum NativeReadError {
    Open,
    Read,
    Finish,
    SnapshotExpired,
}
#[derive(Debug)]
enum ReadError {
    Budget,
    InputCursor,
    OutputCursor,
    Cancelled,
    Native(NativeReadError),
}
impl From<NativeReadError> for ReadError {
    fn from(e: NativeReadError) -> Self {
        Self::Native(e)
    }
}

struct State {
    knobs: [u8; 6],
    seen: String,
    token: CancellationToken,
}
thread_local! {static STATE: RefCell<Option<State>> = const { RefCell::new(None) };}
fn knob(i: usize) -> u8 {
    STATE.with_borrow(|s| s.as_ref().unwrap().knobs[i])
}
fn mark(c: char) {
    STATE.with_borrow_mut(|s| s.as_mut().unwrap().seen.push(c))
}
fn cancel() {
    STATE.with_borrow(|s| s.as_ref().unwrap().token.cancel())
}
async fn port(i: usize, c: char, e: NativeReadError) -> Result<(), NativeReadError> {
    mark(c);
    match knob(i) {
        0 | 3 => Ok(()),
        1 => Err(e),
        2 => {
            cancel();
            pending().await
        }
        4 => pending().await,
        _ => unreachable!(),
    }
}
struct Reader {
    native: Store,
}
struct Store;
impl Store {
    fn snapshot(&self) -> impl Future<Output = Result<NativeSnapshot, NativeReadError>> {
        if knob(0) == 3 {
            cancel();
        }
        async {
            port(0, 'O', NativeReadError::Open).await?;
            Ok(NativeSnapshot {
                inner: Some(PgSnapshot),
                deadline: Instant::now() + Duration::from_secs(5),
            })
        }
    }
}
struct PgSnapshot;
impl PgSnapshot {
    async fn finish(self) -> Result<(), NativeReadError> {
        port(5, 'F', NativeReadError::Finish).await
    }
}
struct NativeSnapshot {
    inner: Option<PgSnapshot>,
    deadline: Instant,
}
impl NativeSnapshot {
    fn contract(&self) -> &'static str {
        "native"
    }
    fn take(&mut self) -> Result<PgSnapshot, NativeReadError> {
        self.inner.take().ok_or(NativeReadError::SnapshotExpired)
    }
    fn page(
        &mut self,
        _: &(),
        _: Option<&u8>,
        _: (),
    ) -> impl Future<Output = Result<NativePage, NativeReadError>> {
        if knob(3) == 3 {
            cancel();
        }
        async {
            port(3, 'R', NativeReadError::Read).await?;
            Ok(NativePage {
                rows: vec![7],
                next: Some(2),
                retained_bytes: 19,
            })
        }
    }
}
struct Query {
    filter: (),
}
struct Cursor(u8);
impl Cursor {
    fn after(&self, _: &Query, _: &str, nonce: Option<&str>) -> Result<u8, ReadError> {
        assert!(nonce.is_none());
        if knob(2) == 1 {
            Err(ReadError::InputCursor)
        } else {
            Ok(self.0)
        }
    }
    fn new(_: &Query, _: &str, nonce: Option<&str>, key: &u8) -> Result<Self, ReadError> {
        assert!(nonce.is_none());
        if knob(4) == 1 {
            return Err(ReadError::OutputCursor);
        }
        if knob(5) == 3 {
            cancel();
        }
        Ok(Self(*key))
    }
}
mod cursor {
    pub fn contract(a: &str) -> String {
        a.to_owned()
    }
}
struct PageBudget;
impl PageBudget {
    fn validate(&self) -> Result<(), ReadError> {
        if knob(1) == 1 {
            Err(ReadError::Budget)
        } else {
            Ok(())
        }
    }
    fn native(&self) {}
}
struct NativePage {
    rows: Vec<u8>,
    next: Option<u8>,
    retained_bytes: u8,
}
struct ResourceHeader(u8);
impl From<u8> for ResourceHeader {
    fn from(a: u8) -> Self {
        Self(a)
    }
}
struct HeaderPage {
    rows: Vec<ResourceHeader>,
    next: Option<Cursor>,
    retained_bytes: u8,
    contract: String,
}
include!("exact.rs");

#[tokio::main(flavor = "current_thread", start_paused = true)]
async fn main() {
    for o in 0..4 {
        for b in 0..2 {
            for i in 0..2 {
                for r in 0..4 {
                    for n in 0..2 {
                        for f in 0..5 {
                            let token = CancellationToken::new();
                            STATE.set(Some(State {
                                knobs: [o, b, i, r, n, f],
                                seen: String::new(),
                                token: token.clone(),
                            }));
                            let result = Reader { native: Store }
                                .live_page(
                                    &Query { filter: () },
                                    Some(&Cursor(1)),
                                    PageBudget,
                                    &token,
                                )
                                .await;
                            let receipt = match result {
                                Ok(page) => {
                                    assert_eq!(
                                        page.rows.into_iter().map(|x| x.0).collect::<Vec<_>>(),
                                        vec![7]
                                    );
                                    assert_eq!(page.next.unwrap().0, 2);
                                    assert_eq!(page.retained_bytes, 19);
                                    assert_eq!(page.contract, "native");
                                    "page"
                                }
                                Err(ReadError::Cancelled) => "cancel",
                                Err(ReadError::Budget) => "budget",
                                Err(ReadError::InputCursor) => "input",
                                Err(ReadError::OutputCursor) => "output",
                                Err(ReadError::Native(NativeReadError::Open)) => "openerr",
                                Err(ReadError::Native(NativeReadError::Read)) => "readerr",
                                Err(ReadError::Native(NativeReadError::Finish)) => "finisherr",
                                Err(ReadError::Native(NativeReadError::SnapshotExpired)) => {
                                    "timeout"
                                }
                            };
                            let seen = STATE.with_borrow(|s| s.as_ref().unwrap().seen.clone());
                            println!("{o}{b}{i}{r}{n}{f}|{receipt}|{seen}");
                        }
                    }
                }
            }
        }
    }
}
