//! Hyper races a new connection against a pooled checkout. If checkout wins,
//! Hyper can spawn the unfinished connection to warm the pool. A cold sweep
//! touches thousands of origins, many of which will not be used again.
//! Stop detached setup on its first background poll, even while waiting
//! for response headers. Never gate a request or close an established socket.
use std::cell::OnceCell;
use std::io;

use tokio_util::sync::{CancellationToken, DropGuard};

tokio::task_local! {
    // Scoped to one request future, including when multiple requests are
    // polled on the same Tokio task. A pool hit needs no token allocation.
    static DEMAND: OnceCell<DropGuard>;
}

pub(super) async fn request<T>(response: impl Future<Output = T>) -> T {
    DEMAND.scope(OnceCell::new(), response).await
}

pub(super) async fn connect<T>(setup: impl Future<Output = io::Result<T>>) -> io::Result<T> {
    // Capture on first poll, before Hyper can move a pending dial to a
    // background task. Connectors outside an uncapped request run normally.
    let Ok(token) = DEMAND.try_with(|slot| {
        slot.get_or_init(|| CancellationToken::new().drop_guard())
            .token()
            .clone()
    }) else {
        return setup.await;
    };
    // Hyper-util polls a foreground dial inline with the request. If a
    // pooled checkout wins, it moves the unfinished future to TokioExecutor.
    // That task cannot inherit this task-local scope. Check before touching
    // the wire again. A retry on the original request remains in scope.
    let mut setup = std::pin::pin!(setup);
    let foreground = std::future::poll_fn(|cx| {
        if DEMAND.try_with(|_| ()).is_err() {
            return std::task::Poll::Ready(Err(io::ErrorKind::Interrupted.into()));
        }
        setup.as_mut().poll(cx)
    });
    tokio::select! {
        biased;
        () = token.cancelled() => Err(io::Error::from(io::ErrorKind::Interrupted)),
        result = foreground => result,
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod lifecycle;
