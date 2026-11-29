use super::{Counters, connection::Socket, error::Source, resolver::Resolver};
use http::Uri;
use hyper_util::{client::legacy::connect::HttpConnector, rt::TokioIo};
use std::{
    future::Future,
    pin::Pin,
    sync::{Arc, Weak},
    task::{Context, Poll},
    time::Instant,
};
use tokio::sync::{OwnedSemaphorePermit, Semaphore};
use tower_service::Service;

type Connecting = Pin<Box<dyn Future<Output = Result<TokioIo<Socket>, Source>> + Send>>;

#[derive(Clone)]
pub(super) struct Connector {
    inner: HttpConnector<Resolver>,
    slots: Arc<Semaphore>,
    counters: Arc<Counters>,
    pools: Weak<super::pools::Pools>,
}

impl Connector {
    pub(super) fn new(cap: usize, counters: Arc<Counters>) -> Result<Self, std::io::Error> {
        let mut inner = HttpConnector::new_with_resolver(Resolver::new()?);
        inner.enforce_http(false);

        inner.set_happy_eyeballs_timeout(None);
        inner.set_nodelay(true);
        Ok(Self {
            inner,
            slots: Arc::new(Semaphore::new(cap)),
            counters,
            pools: Weak::new(),
        })
    }

    pub(super) fn with_pools(mut self, pools: Weak<super::pools::Pools>) -> Self {
        self.pools = pools;
        self
    }
}

impl Service<Uri> for Connector {
    type Response = TokioIo<Socket>;
    type Error = Source;
    type Future = Connecting;

    fn poll_ready(&mut self, cx: &mut Context<'_>) -> Poll<Result<(), Self::Error>> {
        self.inner.poll_ready(cx).map_err(Into::into)
    }

    fn call(&mut self, uri: Uri) -> Self::Future {
        let mut inner = self.inner.clone();
        let slots = Arc::clone(&self.slots);
        let counters = Arc::clone(&self.counters);
        let pools = self.pools.clone();
        Box::pin(async move {
            let started = Instant::now();
            let permit = reserve(slots, pools).await?;
            counters.connection_admission(started.elapsed());
            let socket = inner.call(uri).await?.into_inner();
            Ok(TokioIo::new(Socket::new(socket, counters, permit)))
        })
    }
}

async fn reserve(
    slots: Arc<Semaphore>,
    pools: Weak<super::pools::Pools>,
) -> Result<OwnedSemaphorePermit, Source> {
    if let Ok(permit) = Arc::clone(&slots).try_acquire_owned() {
        return Ok(permit);
    }
    let Some(pools) = pools.upgrade() else {
        return Ok(slots.acquire_owned().await?);
    };
    let acquire = slots.acquire_owned();
    tokio::pin!(acquire);
    loop {
        // Register before inspecting idle pools or active-request completion.
        let changed = pools.changed.notified();
        tokio::pin!(changed);
        changed.as_mut().enable();
        // Poll the same acquire future each time, preserving semaphore FIFO.
        let ready = std::future::poll_fn(|cx| match acquire.as_mut().poll(cx) {
            Poll::Ready(result) => Poll::Ready(Some(result)),
            Poll::Pending => Poll::Ready(None),
        })
        .await;
        if let Some(result) = ready {
            return Ok(result?);
        }
        if pools.retire_idle() {
            // Closing an idle Hyper sender wakes its connection driver. A pool
            // can also be empty after a failed connection: keep retiring idle
            // metadata instead of waiting for a permit it could never release.
            tokio::task::yield_now().await;
            continue;
        }
        tokio::select! {
            permit = &mut acquire => return Ok(permit?),
            () = &mut changed => {},
        }
    }
}
