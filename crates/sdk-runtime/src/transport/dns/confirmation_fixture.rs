use std::future::Future;
use std::io;
use std::net::SocketAddr;
use std::pin::Pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::task::{Context, Poll};

use hyper_util::client::legacy::connect::HttpConnector;
use hyper_util::client::legacy::connect::dns::Name;
use tower_service::Service;

use super::SharedResolver;

const NEGATIVE: &str = "Name or service not known";

#[derive(Clone)]
struct NegativeResolver {
    calls: Arc<AtomicUsize>,
}

impl Service<Name> for NegativeResolver {
    type Response = Vec<SocketAddr>;
    type Error = io::Error;
    type Future = Pin<Box<dyn Future<Output = io::Result<Self::Response>> + Send>>;

    fn poll_ready(&mut self, _context: &mut Context<'_>) -> Poll<io::Result<()>> {
        Poll::Ready(Ok(()))
    }

    fn call(&mut self, _name: Name) -> Self::Future {
        self.calls.fetch_add(1, Ordering::SeqCst);
        Box::pin(async { Err(io::Error::new(io::ErrorKind::NotFound, NEGATIVE)) })
    }
}

pub(crate) async fn confirmed_absent_api_error()
-> Result<inventory_engine::limiter::ApiError, String> {
    let inner = NegativeResolver {
        calls: Arc::new(AtomicUsize::new(0)),
    };
    let calls = Arc::clone(&inner.calls);
    let mut connector = HttpConnector::new_with_resolver(SharedResolver::new(inner));
    let uri: http::Uri = "http://confirmed.example.test/"
        .parse()
        .map_err(|error| format!("invalid fixture URI: {error}"))?;
    let error = tokio::time::timeout(std::time::Duration::from_secs(2), connector.call(uri))
        .await
        .map_err(|_| "DNS confirmation fixture exceeded its deterministic deadline".to_owned())?
        .err()
        .ok_or_else(|| "negative resolver unexpectedly connected".to_owned())?;
    let mapped = crate::error::SdkServiceError::dispatch_failure(Box::new(error));
    let count = calls.load(Ordering::SeqCst);
    if count != 2 {
        return Err(format!(
            "expected initial and confirming DNS lookups, got {count}"
        ));
    }
    Ok(mapped.into_api_error())
}
