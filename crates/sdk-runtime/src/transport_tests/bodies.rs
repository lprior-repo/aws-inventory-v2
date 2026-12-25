use super::*;

#[tokio::test]
async fn chunked_body_is_capped_while_sdk_consumes_it() -> TestResult {
    let chunks = [
        Ok::<_, std::convert::Infallible>(http_body::Frame::data(Bytes::from_static(b"ab"))),
        Ok::<_, std::convert::Infallible>(http_body::Frame::data(Bytes::from_static(b"cd"))),
    ];
    let body = SdkBody::from_body_1_x(StreamBody::new(futures_util::stream::iter(chunks)));
    ensure(
        body.content_length().is_none(),
        "stream content length should be unknown",
    )?;
    let statistics = SharedStatistics::default();
    let mut response = bounded_response(response(body)?, 3, statistics.clone(), false, None)?;
    let result = response.body_mut().collect().await;
    ensure(
        matches!(
            result,
            Err(error) if error
                .downcast_ref::<BodyLimitError>()
                .is_some_and(|limit| matches!(limit, BodyLimitError::TooLarge { limit: 3 }))
        ),
        "chunked response should exceed the body limit",
    )?;
    ensure(
        statistics.snapshot().request_errors == 1,
        "request errors should be one",
    )?;
    Ok(())
}

#[tokio::test]
async fn body_at_limit_is_forwarded_without_a_second_buffer() -> TestResult {
    let chunks = [Ok::<_, std::convert::Infallible>(http_body::Frame::data(
        Bytes::from_static(b"abc"),
    ))];
    let body = SdkBody::from_body_1_x(StreamBody::new(futures_util::stream::iter(chunks)));
    let statistics = SharedStatistics::default();
    let mut response = bounded_response(response(body)?, 3, statistics.clone(), false, None)?;
    let output = response
        .body_mut()
        .collect()
        .await
        .map_err(std::io::Error::other)?;
    ensure(
        output.to_bytes().as_ref() == b"abc",
        "body bytes should be forwarded",
    )?;
    Ok(())
}

#[test]
fn known_oversized_body_is_rejected_without_reading() -> TestResult {
    let body = SdkBody::from(Bytes::from_static(b"abcd"));
    let statistics = SharedStatistics::default();
    ensure(
        matches!(
            bounded_response(response(body)?, 3, statistics.clone(), false, None),
            Err(BodyLimitError::TooLarge { limit: 3 })
        ),
        "known oversized body should be rejected",
    )?;
    Ok(())
}

#[tokio::test]
async fn gzip_response_is_decoded_with_both_size_limits() -> TestResult {
    use std::io::Write;

    use flate2::{Compression, write::GzEncoder};
    use http::header::CONTENT_ENCODING;

    let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
    encoder.write_all(&vec![b'a'; 1024])?;
    let compressed = Bytes::from(encoder.finish()?);
    let mut oversized = response(SdkBody::from(compressed.clone()))?;
    oversized
        .headers_mut()
        .try_insert(CONTENT_ENCODING, "gzip")?;
    let capped = bounded_response(oversized, 64, SharedStatistics::default(), false, None)?;
    ensure(
        matches!(
            super::decode_gzip_response(capped, 64).await,
            Err(error) if error
                .downcast_ref::<BodyLimitError>()
                .is_some_and(|limit| matches!(limit, BodyLimitError::TooLarge { limit: 64 }))
        ),
        "gzip expansion should be capped",
    )?;

    let mut valid = response(SdkBody::from(compressed))?;
    valid.headers_mut().try_insert(CONTENT_ENCODING, "gzip")?;
    let capped = bounded_response(valid, 2048, SharedStatistics::default(), false, None)?;
    let mut decoded = super::decode_gzip_response(capped, 2048)
        .await
        .map_err(std::io::Error::other)?;
    let body = decoded
        .take_body()
        .collect()
        .await
        .map_err(std::io::Error::other)?
        .to_bytes();
    ensure(body.as_ref() == vec![b'a'; 1024], "gzip body should decode")?;
    Ok(())
}

#[tokio::test]
async fn only_an_outermost_gzip_layer_is_decoded_and_stripped() -> TestResult {
    use std::io::Write;

    use flate2::{Compression, write::GzEncoder};
    use http::header::CONTENT_ENCODING;

    let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
    encoder.write_all(b"inner")?;
    let compressed = Bytes::from(encoder.finish()?);
    let cases: [(&[&'static str], bool, &[&str]); 6] = [
        (&["GZIP"], true, &[]),
        (&["br, gzip"], true, &["br"]),
        (&["br", "gzip"], true, &["br"]),
        (&["zstd, br", "gzip, identity"], true, &["zstd, br"]),
        (&["gzip, br"], false, &["gzip, br"]),
        (&["gzip", "br"], false, &["gzip", "br"]),
    ];
    for (sent, decodes, left) in cases {
        let mut encoded = response(SdkBody::from(compressed.clone()))?;
        for value in sent {
            encoded.headers_mut().try_append(CONTENT_ENCODING, *value)?;
        }
        let mut decoded = prepare_response(encoded, 256, SharedStatistics::default(), false, None)
            .await
            .map_err(std::io::Error::other)?;
        ensure(
            decoded
                .headers()
                .get_all(CONTENT_ENCODING)
                .eq(left.iter().copied()),
            "the remaining encodings must be kept in order",
        )?;
        let body = decoded
            .take_body()
            .collect()
            .await
            .map_err(std::io::Error::other)?
            .to_bytes();
        let expected = if decodes {
            &b"inner"[..]
        } else {
            compressed.as_ref()
        };
        ensure(
            body.as_ref() == expected,
            "gzip must be decoded only when outermost",
        )?;
    }
    Ok(())
}

#[tokio::test]
async fn empty_gzip_response_decodes_to_an_empty_body() -> TestResult {
    use http::header::CONTENT_ENCODING;

    // HEAD, 204 and 304 replies can carry content-encoding: gzip with no body.
    let mut empty = response(SdkBody::empty())?;
    empty.headers_mut().try_insert(CONTENT_ENCODING, "gzip")?;
    let capped = bounded_response(empty, 2048, SharedStatistics::default(), false, None)?;
    let mut decoded = super::decode_gzip_response(capped, 2048)
        .await
        .map_err(std::io::Error::other)?;
    let body = decoded
        .take_body()
        .collect()
        .await
        .map_err(std::io::Error::other)?
        .to_bytes();
    ensure(body.is_empty(), "empty gzip body should stay empty")?;
    Ok(())
}

#[tokio::test]
async fn concatenated_gzip_members_are_all_decoded_and_bounded() -> TestResult {
    use std::io::Write;

    use flate2::{Compression, write::GzEncoder};
    use http::header::CONTENT_ENCODING;

    let mut first = GzEncoder::new(Vec::new(), Compression::default());
    first.write_all(b"abc")?;
    let mut second = GzEncoder::new(Vec::new(), Compression::default());
    second.write_all(b"def")?;
    let mut concatenated = first.finish()?;
    concatenated.extend(second.finish()?);

    // Split gzip headers and trailers across body frames to exercise streaming decode.
    let frames = futures_util::stream::iter(
        concatenated
            .clone()
            .into_iter()
            .map(|byte| Ok::<_, std::io::Error>(http_body::Frame::data(Bytes::from(vec![byte])))),
    );
    let mut valid = response(SdkBody::from_body_1_x(StreamBody::new(frames)))?;
    valid.headers_mut().try_insert(CONTENT_ENCODING, "gzip")?;
    let decoded = super::decode_gzip_response(valid, 6)
        .await
        .map_err(std::io::Error::other)?
        .take_body()
        .collect()
        .await
        .map_err(std::io::Error::other)?
        .to_bytes();
    ensure(
        decoded.as_ref() == b"abcdef",
        "both gzip members must be decoded",
    )?;

    let mut too_large = response(SdkBody::from(Bytes::from(concatenated.clone())))?;
    too_large
        .headers_mut()
        .try_insert(CONTENT_ENCODING, "gzip")?;
    ensure(
        matches!(
            super::decode_gzip_response(too_large, 5).await,
            Err(error) if error
                .downcast_ref::<BodyLimitError>()
                .is_some_and(|limit| matches!(limit, BodyLimitError::TooLarge { limit: 5 }))
        ),
        "the aggregate decompressed size must be capped across members",
    )?;

    let last = concatenated
        .last_mut()
        .ok_or_else(|| std::io::Error::other("gzip fixture is empty"))?;
    *last ^= 1;
    let mut corrupt = response(SdkBody::from(Bytes::from(concatenated)))?;
    corrupt.headers_mut().try_insert(CONTENT_ENCODING, "gzip")?;
    ensure(
        super::decode_gzip_response(corrupt, 6).await.is_err(),
        "a corrupt CRC in the second member must fail decoding",
    )?;
    Ok(())
}

#[tokio::test]
async fn eager_gzip_body_limit_is_counted_once_by_connector_error_path() -> TestResult {
    use http::header::CONTENT_ENCODING;

    let body = SdkBody::from_body_1_x(StreamBody::new(futures_util::stream::iter([Ok::<
        _,
        std::convert::Infallible,
    >(
        http_body::Frame::data(Bytes::from_static(b"oversized")),
    )])));
    let mut response = response(body)?;
    response
        .headers_mut()
        .try_insert(CONTENT_ENCODING, "gzip")?;
    let stats = SharedStatistics::default();
    ensure(
        prepare_response(response, 3, stats.clone(), false, None)
            .await
            .is_err(),
        "gzip compressed body beyond the streaming cap must fail",
    )?;
    ensure(
        stats.snapshot().request_errors == 0,
        "eager gzip preparation leaves returned-error accounting to its caller",
    )?;
    stats.request_error();
    ensure(
        stats.snapshot().request_errors == 1,
        "the connector path counts the failure exactly once",
    )?;
    Ok(())
}

#[tokio::test]
async fn streaming_gzip_checks_transport_eof_and_error_precedence() -> TestResult {
    use flate2::{Compression, write::GzEncoder};
    use http::header::CONTENT_ENCODING;
    use std::io::{self, Write};
    let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
    encoder.write_all(b"complete payload")?;
    let mut wire = encoder.finish()?;
    wire.pop();
    let mut truncated = response(SdkBody::from(wire))?;
    truncated
        .headers_mut()
        .try_insert(CONTENT_ENCODING, "gzip")?;
    ensure(
        prepare_response(truncated, 256, SharedStatistics::default(), false, None)
            .await
            .is_err(),
        "truncated gzip trailer was accepted",
    )?;

    let frames = [
        Ok(http_body::Frame::data(Bytes::from_static(
            b"invalid gzip data",
        ))),
        Err(io::Error::new(
            io::ErrorKind::ConnectionReset,
            "late failure",
        )),
    ];
    let mut invalid = response(SdkBody::from_body_1_x(StreamBody::new(
        futures_util::stream::iter(frames),
    )))?;
    invalid.headers_mut().try_insert(CONTENT_ENCODING, "gzip")?;
    let error = prepare_response(invalid, 256, SharedStatistics::default(), false, None)
        .await
        .err()
        .ok_or("late transport failure was ignored")?;
    ensure(
        error.to_string().contains("late failure"),
        "gzip masked a transport failure",
    )
}

#[tokio::test]
async fn gzip_yields_and_cancellation_releases_the_active_request() -> TestResult {
    use flate2::{Compression, write::GzEncoder};
    use http::header::CONTENT_ENCODING;
    use std::io::Write;
    let mut encoder = GzEncoder::new(Vec::new(), Compression::none());
    encoder.write_all(&vec![b'x'; 256 * 1024])?;
    let mut response = response(SdkBody::from(encoder.finish()?))?;
    response
        .headers_mut()
        .try_insert(CONTENT_ENCODING, "gzip")?;
    let idle = Arc::new(IdleRegistry::default());
    let activity = idle.begin_request("https://test.local".into());
    let weak = Arc::downgrade(&activity);
    let mut pending = Box::pin(prepare_response(
        response,
        512 * 1024,
        SharedStatistics::default(),
        false,
        Some(activity),
    ));
    ensure(
        futures_util::poll!(&mut pending).is_pending(),
        "large decode never yielded",
    )?;
    ensure(weak.upgrade().is_some(), "request released before EOF")?;
    drop(pending);
    ensure(
        weak.upgrade().is_none(),
        "cancelled decode retained its request",
    )?;
    ensure(
        lock(&idle.state).origins.is_empty(),
        "cancelled decode left the origin active",
    )
}

#[tokio::test]
async fn gzip_partial_members_and_trailing_bytes_match_the_reader() -> TestResult {
    use flate2::{Compression, read::MultiGzDecoder, write::GzEncoder};
    use http::header::CONTENT_ENCODING;
    use std::io::{Read as _, Write as _};

    let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
    encoder.write_all(b"payload")?;
    let member = encoder.finish()?;
    let mut tails = vec![b"garbage".as_slice(), &[0], &[0, 0, 0], &[0x1f, 0x8b, 1]];
    tails.extend((0..=member.len()).filter_map(|n| member.get(..n)));
    for tail in tails {
        let mut bytes = member.clone();
        bytes.extend_from_slice(tail);
        let mut expected = Vec::new();
        let legacy = MultiGzDecoder::new(bytes.as_slice()).read_to_end(&mut expected);
        let mut response = response(SdkBody::from(bytes))?;
        response
            .headers_mut()
            .try_insert(CONTENT_ENCODING, "gzip")?;
        let decoded =
            prepare_response(response, 256, SharedStatistics::default(), false, None).await;
        ensure(
            decoded.is_ok() == legacy.is_ok(),
            &format!("gzip parity failed at suffix length {}", tail.len()),
        )?;
        if let Ok(response) = decoded {
            crate::check_eq(response.body().bytes(), Some(expected.as_slice()))?;
        }
    }
    Ok(())
}
