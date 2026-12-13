use std::io::Read as StdRead;
use std::sync::Arc;

use aws_smithy_runtime_api::box_error::BoxError;
use aws_smithy_runtime_api::client::orchestrator::HttpResponse;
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

pub(crate) async fn prepare_response(
    response: HttpResponse,
    limit: usize,
    stats: SharedStatistics,
    http_error: bool,
    activity: Option<Arc<RequestActivity>>,
) -> Result<HttpResponse, BoxError> {
    let is_gzip = response
        .headers()
        .get(CONTENT_ENCODING)
        .is_some_and(|value| {
            value
                .split(',')
                .any(|encoding| encoding.trim().eq_ignore_ascii_case("gzip"))
        });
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
    let is_gzip = response
        .headers()
        .get(CONTENT_ENCODING)
        .is_some_and(|value| {
            value
                .split(',')
                .any(|encoding| encoding.trim().eq_ignore_ascii_case("gzip"))
        });
    if !is_gzip {
        return Ok(response);
    }
    // Preserve the compressed EOF and error checks while avoiding a second
    // contiguous copy. Consumed frame buffers can drop as decoding progresses.
    let compressed = response.take_body().collect().await?.aggregate();
    let decoder = flate2::read::MultiGzDecoder::new(compressed.reader());
    let mut decoded = Vec::new();
    decoder
        .take(u64_or_max(limit).saturating_add(1))
        .read_to_end(&mut decoded)
        .map_err(BoxError::from)?;
    if decoded.len() > limit {
        return Err(Box::new(BodyLimitError::TooLarge { limit }));
    }
    response.headers_mut().remove(CONTENT_ENCODING);
    response.headers_mut().remove(CONTENT_LENGTH);
    *response.body_mut() = SdkBody::from(Bytes::from(decoded));
    Ok(response)
}
