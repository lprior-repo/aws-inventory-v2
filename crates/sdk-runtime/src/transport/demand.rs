use std::cell::OnceCell;
use std::io;

use tokio_util::sync::{CancellationToken, DropGuard};

tokio::task_local! {
    static DEMAND: OnceCell<DropGuard>;
}

pub(super) async fn request<T>(response: impl Future<Output = T>) -> T {
    DEMAND.scope(OnceCell::new(), response).await
}

pub(super) async fn connect<T>(setup: impl Future<Output = io::Result<T>>) -> io::Result<T> {
    let Ok(token) = DEMAND.try_with(|slot| {
        slot.get_or_init(|| CancellationToken::new().drop_guard())
            .token()
            .clone()
    }) else {
        return setup.await;
    };
    let mut inner_setup = std::pin::pin!(setup);
    let foreground = std::future::poll_fn(|cx| {
        if DEMAND.try_with(|_| ()).is_err() {
            return std::task::Poll::Ready(Err(io::ErrorKind::Interrupted.into()));
        }
        inner_setup.as_mut().poll(cx)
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
