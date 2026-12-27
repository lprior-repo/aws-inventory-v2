use std::io::{self, Write};
use std::sync::Arc;

use aws_smithy_runtime_api::box_error::BoxError;
use aws_smithy_runtime_api::client::orchestrator::HttpResponse;
use aws_smithy_runtime_api::http::Headers;
use aws_smithy_types::body::SdkBody;
use bytes::{Buf, Bytes};
use futures_util::stream;
use http::header::{CONTENT_ENCODING, CONTENT_LENGTH};
use http_body::Frame;
use http_body_util::{BodyExt, StreamBody};
use thiserror::Error;

use crate::response_metadata::ResponseBodyEof;
use crate::stats::SharedStatistics;
use crate::transport::{RequestActivity, u64_or_max};

#[derive(Debug, Error)]
pub enum BodyLimitError {
    #[error("SDK response body exceeds configured maximum of {limit} bytes")]
    TooLarge { limit: usize },
}

pub(crate) fn bounded_response(
    mut response: HttpResponse,
    limit: usize,
    stats: SharedStatistics,
    http_error: bool,
    activity: Option<Arc<RequestActivity>>,
) -> Result<HttpResponse, BodyLimitError> {
    let body = response.take_body();
    let maximum = u64_or_max(limit);
    if body.content_length().is_some_and(|size| size > maximum) {
        return Err(BodyLimitError::TooLarge { limit });
    }
    let body_eof = response.extension::<ResponseBodyEof>().cloned();
    let capped_body = stream::try_unfold(
        (body, 0_u64, body_eof, activity),
        move |(mut body, total, body_eof, activity)| {
            let stats = stats.clone();
            async move {
                match body.frame().await {
                    None => {
                        if let Some(body_eof) = body_eof.as_ref() {
                            body_eof.mark_complete();
                        }
                        if let Some(activity) = activity.as_ref() {
                            activity.finish();
                        }
                        Ok(None)
                    }
                    Some(Err(error)) => {
                        if !http_error {
                            stats.request_error();
                        }
                        Err(error)
                    }
                    Some(Ok(frame)) => match frame.into_data() {
                        Ok(bytes) => {
                            let chunk_size = u64_or_max(bytes.len());
                            let next_total = match total.checked_add(chunk_size) {
                                Some(total) if total <= maximum => total,
                                _ => {
                                    if !http_error {
                                        stats.request_error();
                                    }
                                    let error: BoxError =
                                        Box::new(BodyLimitError::TooLarge { limit });
                                    return Err(error);
                                }
                            };
                            Ok(Some((
                                Frame::data(bytes),
                                (body, next_total, body_eof, activity),
                            )))
                        }
                        Err(frame) => Ok(Some((frame, (body, total, body_eof, activity)))),
                    },
                }
            }
        },
    );
    *response.body_mut() = SdkBody::from_body_1_x(StreamBody::new(capped_body));
    Ok(response)
}

fn encodings(headers: &Headers) -> impl Iterator<Item = &str> {
    headers
        .get_all(CONTENT_ENCODING)
        .flat_map(|value| value.split(','))
        .map(str::trim)
        .filter(|encoding| !encoding.is_empty() && !encoding.eq_ignore_ascii_case("identity"))
}

fn outermost_is_gzip(headers: &Headers) -> bool {
    encodings(headers)
        .last()
        .is_some_and(|encoding| encoding.eq_ignore_ascii_case("gzip"))
}

fn strip_outermost_encoding(headers: &mut Headers) -> Result<(), BoxError> {
    let mut remaining = encodings(headers).collect::<Vec<_>>();
    remaining.pop();
    let remaining = remaining.join(", ");
    headers.remove(CONTENT_ENCODING);
    if !remaining.is_empty() {
        headers.try_insert(CONTENT_ENCODING, remaining)?;
    }
    Ok(())
}

pub(crate) async fn prepare_response(
    response: HttpResponse,
    limit: usize,
    stats: SharedStatistics,
    http_error: bool,
    activity: Option<Arc<RequestActivity>>,
) -> Result<HttpResponse, BoxError> {
    let is_gzip = outermost_is_gzip(response.headers());
    let mut response = bounded_response(response, limit, stats, http_error || is_gzip, activity)?;
    if http_error && !is_gzip {
        let body = response.take_body().collect().await?.to_bytes();
        *response.body_mut() = SdkBody::from(body);
    }
    decode_gzip_response(response, limit).await
}

pub(crate) async fn decode_gzip_response(
    mut response: HttpResponse,
    limit: usize,
) -> Result<HttpResponse, BoxError> {
    let is_gzip = outermost_is_gzip(response.headers());
    if !is_gzip {
        return Ok(response);
    }
    let decoded = inflate(response.take_body(), limit).await?;
    strip_outermost_encoding(response.headers_mut())?;
    response.headers_mut().remove(CONTENT_LENGTH);
    *response.body_mut() = SdkBody::from(Bytes::from(decoded));
    Ok(response)
}

struct Decoded {
    bytes: Vec<u8>,
    limit: usize,
}

impl Write for Decoded {
    fn write(&mut self, chunk: &[u8]) -> io::Result<usize> {
        if chunk.len() > self.limit.saturating_sub(self.bytes.len()) {
            return Err(io::Error::other(BodyLimitError::TooLarge {
                limit: self.limit,
            }));
        }
        // A partial first deflate block can otherwise double a nearly full
        // buffer just before EOF. Keep geometric growth within the byte cap.
        let needed = self.bytes.len().saturating_add(chunk.len());
        if needed > self.bytes.capacity() {
            let capacity = needed
                .checked_next_power_of_two()
                .unwrap_or(self.limit)
                .min(self.limit);
            self.bytes
                .reserve_exact(capacity.saturating_sub(self.bytes.len()));
        }
        self.bytes.extend_from_slice(chunk);
        Ok(chunk.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

fn decode_error(error: io::Error) -> BoxError {
    // Dispatch classifies a body limit by its concrete error type.
    if let Some(BodyLimitError::TooLarge { limit }) = error
        .get_ref()
        .and_then(|cause| cause.downcast_ref::<BodyLimitError>())
    {
        return Box::new(BodyLimitError::TooLarge { limit: *limit });
    }
    Box::new(error)
}

async fn inflate(mut body: SdkBody, limit: usize) -> Result<Vec<u8>, BoxError> {
    let mut decoding = Ok(flate2::write::MultiGzDecoder::new(Decoded {
        bytes: Vec::new(),
        limit,
    }));
    let mut work = 0_usize;
    let mut frames = 0_usize;
    let mut fed = false;
    while let Some(frame) = body.frame().await {
        let frame = frame?;
        frames = frames.saturating_add(1);
        if frames >= 128 {
            tokio::task::yield_now().await;
            frames = 0;
        }
        // Keep draining the bounded body on decode failure. A later framing
        // error or compressed-size violation takes precedence, as with collect.
        let Ok(decoder) = &mut decoding else {
            continue;
        };
        let Ok(mut bytes) = frame.into_data() else {
            continue;
        };
        fed |= !bytes.is_empty();
        // A small deflate block can expand by orders of magnitude. Check
        // output progress between decoder writes, even within a single frame.
        while !bytes.is_empty() {
            let before = decoder.get_ref().bytes.len();
            let block = bytes.get(..4096).unwrap_or(&bytes);
            let consumed = match decoder.write(block) {
                Ok(0) => {
                    decoding = Err(io::ErrorKind::WriteZero.into());
                    break;
                }
                Ok(n) => n,
                Err(error) => {
                    decoding = Err(error);
                    break;
                }
            };
            bytes.advance(consumed);
            work = work
                .saturating_add(consumed)
                .saturating_add(decoder.get_ref().bytes.len().saturating_sub(before));
            if work >= 64 * 1024 {
                tokio::task::yield_now().await;
                work = 0;
            }
        }
    }
    // HEAD, 204 and 304 replies may advertise gzip with no body at all; an
    // empty input is an empty body, not a truncated stream.
    if !fed {
        return Ok(Vec::new());
    }
    Ok(decoding
        .and_then(|decoder| decoder.finish())
        .map_err(decode_error)?
        .bytes)
}
