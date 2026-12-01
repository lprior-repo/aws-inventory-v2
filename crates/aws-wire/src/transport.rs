mod body;
mod bounded;
mod config;
mod connection;
mod connector;
mod counters;
mod error;
mod latency;
mod pools;
mod resolver;
mod response;
mod trust;

use bounded::Bounded;
use bytes::Bytes;
use http::{
    HeaderMap, Request, StatusCode, Version,
    header::{ACCEPT_ENCODING, HOST},
};
use http_body_util::{Full, Limited};
use hyper::body::{Body, Incoming};
use hyper_util::client::legacy::{
    Client as Pool,
    connect::{CaptureConnection, capture_connection},
};
use std::sync::Arc;

pub use config::Config;
use connector::Connector;
use counters::Counters;
pub use counters::{HostConnections, Statistics};
pub use error::TransportError;
pub use latency::{ApiLatencySummary, LatencySummary, ServiceLatencySummary};

type HttpPool = Pool<Bounded<hyper_rustls::HttpsConnector<Connector>>, Full<Bytes>>;

#[derive(Debug)]
pub struct Response {
    pub status: StatusCode,

    pub headers: HeaderMap,

    pub body: Bytes,

    pub version: Version,
}

#[derive(Clone)]
pub struct Client {
    pools: Arc<pools::Pools>,
    config: Arc<Config>,
    counters: Arc<Counters>,
}

impl Client {
    pub fn new(config: Config) -> Result<Self, TransportError> {
        config.validate()?;
        let counters = Arc::new(Counters::default());
        let pools = pools::Pools::new(&config, Arc::clone(&counters))?;
        Ok(Self {
            pools,
            config: Arc::new(config),
            counters,
        })
    }

    pub async fn send(&self, mut request: Request<Bytes>) -> Result<Response, TransportError> {
        self.validate(&request)?;
        // Hyper writes Host for HTTP/1.1 and :authority for HTTP/2. Sending
        // both over HTTP/2 can invalidate the signature AWS computes.
        if redundant_host(&request) {
            request.headers_mut().remove(HOST);
        }
        request
            .headers_mut()
            .entry(ACCEPT_ENCODING)
            .or_insert(http::HeaderValue::from_static("gzip"));
        self.counters.sent();
        let mut request = request.map(Full::new);
        let guard = InFlight(Some(capture_connection(&mut request)));
        let result = tokio::time::timeout(self.config.request_deadline, self.exchange(request))
            .await
            .map_err(|_| TransportError::Timeout)
            .and_then(|result| result);
        if matches!(result, Err(TransportError::Timeout)) {
            self.counters.timed_out();
        }
        let response = result?;
        guard.complete();
        Ok(response)
    }

    #[must_use]
    pub fn statistics(&self) -> Statistics {
        self.counters.snapshot()
    }

    #[must_use]
    pub fn successful_api_latency(&self) -> ApiLatencySummary {
        self.counters.successful_api_latency()
    }

    pub fn record_successful_api_latency(&self, service: &str, elapsed: std::time::Duration) {
        self.counters
            .record_successful_api_latency(service, elapsed);
    }

    pub fn register_successful_api_latency_services<'a>(
        &self,
        services: impl IntoIterator<Item = &'a str>,
    ) {
        self.counters
            .register_successful_api_latency_services(services);
    }

    #[must_use]
    pub fn hosts(&self) -> Vec<HostConnections> {
        self.counters.host_connections()
    }

    fn validate(&self, request: &Request<Bytes>) -> Result<(), TransportError> {
        let uri = request.uri();
        let allowed = uri.scheme_str() == Some("https")
            || (self.config.allow_plain_http && uri.scheme_str() == Some("http"));
        if !allowed || uri.host().is_none() || request.method() == http::Method::CONNECT {
            return Err(TransportError::InvalidRequest(
                "absolute HTTP(S) URI required; CONNECT forbidden",
            ));
        }
        Ok(())
    }

    async fn exchange(&self, request: Request<Full<Bytes>>) -> Result<Response, TransportError> {
        let lease = self.pools.checkout(request.uri())?;
        let response = lease.request(request).await?;
        let (mut parts, body) = response.into_parts();
        if parts.version == Version::HTTP_2 {
            self.counters.http2();
        }
        let body = body::collect(self.bounded_body(body)?)
            .await
            .map_err(|error| self.body_error(error))?;
        let body = response::decompress(body, &mut parts.headers, self.config.response_body_limit)?;
        Ok(Response {
            status: parts.status,
            headers: parts.headers,
            body,
            version: parts.version,
        })
    }

    fn bounded_body(&self, body: Incoming) -> Result<Limited<Incoming>, TransportError> {
        let within = usize::try_from(body.size_hint().lower())
            .is_ok_and(|length| length <= self.config.response_body_limit);
        if !within {
            return Err(TransportError::BodyTooLarge {
                limit: self.config.response_body_limit,
            });
        }
        Ok(Limited::new(body, self.config.response_body_limit))
    }

    fn body_error(&self, error: error::Source) -> TransportError {
        if error.is::<http_body_util::LengthLimitError>() {
            return TransportError::BodyTooLarge {
                limit: self.config.response_body_limit,
            };
        }
        error::classify(error)
    }
}

fn redundant_host(request: &Request<Bytes>) -> bool {
    let Some(authority) = request.uri().authority() else {
        return false;
    };
    let hosts = request.headers().get_all(HOST);
    let mut values = hosts.iter();
    values
        .next()
        .is_some_and(|value| value == authority.as_str())
        && values.next().is_none()
}

struct InFlight(Option<CaptureConnection>);

impl InFlight {
    fn complete(mut self) {
        self.0 = None;
    }
}

impl Drop for InFlight {
    fn drop(&mut self) {
        if let Some(captured) = &self.0
            && let Some(connection) = captured.connection_metadata().as_ref()
            && !connection.is_negotiated_h2()
        {
            connection.poison();
        }
    }
}
