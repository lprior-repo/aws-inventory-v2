#![forbid(unsafe_code)]

use std::collections::BTreeMap;

use aws_smithy_http_client::test_util::{ReplayEvent, StaticReplayClient};
use aws_smithy_types::body::SdkBody;
use inventory_core::catalog::{Catalog, Target};
use inventory_core::record::{FieldId, Key, Record, Value, ValueRef};

use super::common::{
    TestResult, assert_request_count, context, find_operation, read_sdk_parity_catalog,
    run_with_stack, shape_member, shape_member_definition,
};

const ENDPOINT: &str = "https://iam.fixture.invalid";
const SERIAL_A: &str = "arn:aws:iam::123456789012:mfa/fixture-user-a";
const SERIAL_B: &str = "arn:aws:iam::123456789012:mfa/fixture-user-b";
const SEED_A_SENTINEL: &[u8] = b"SENTINEL-BASE32-SEED-0001";
const QR_A_SENTINEL: &[u8] = b"SENTINEL-QR-PNG-0002";
const SEED_B_SENTINEL: &[u8] = b"SENTINEL-BASE32-SEED-0003";
const QR_B_SENTINEL: &[u8] = b"SENTINEL-QR-PNG-0004";
const SEED_A_BASE64: &str = "U0VOVElORUwtQkFTRTMyLVNFRUQtMDAwMQ==";
const QR_A_BASE64: &str = "U0VOVElORUwtUVItUE5HLTAwMDI=";
const SEED_B_BASE64: &str = "U0VOVElORUwtQkFTRTMyLVNFRUQtMDAwMw==";
const QR_B_BASE64: &str = "U0VOVElORUwtUVItUE5HLTAwMDQ=";
const MARKER: &str = "fixture-marker-2";
const FIRST_REQUEST_BODY: &str = "Action=ListVirtualMFADevices&Version=2010-05-08";
const SECOND_REQUEST_BODY: &str =
    "Action=ListVirtualMFADevices&Version=2010-05-08&Marker=fixture-marker-2";

#[test]
fn list_virtual_mfa_devices_drops_seed_and_qr_before_record_persistence() -> TestResult<()> {
    run_with_stack(drops_seed_and_qr_body)
}

async fn drops_seed_and_qr_body() -> TestResult<()> {
    let catalog_bytes = read_sdk_parity_catalog()?;
    let fields = virtual_mfa_fields(&catalog_bytes)?;
    let replay = replay_client()?;
    let sdk_context = context(ENDPOINT, replay.clone()).await?;
    let page = inventory_sdk_services::invoke(
        &sdk_context,
        "iam",
        "ListVirtualMFADevices",
        Value::Map(BTreeMap::new()),
    )
    .await?;
    assert_request_count(&replay, 1)?;
    assert_request_shape(&replay, 0, FIRST_REQUEST_BODY)?;
    assert_devices_redacted(&page.record, fields, &[SERIAL_A, SERIAL_B])?;
    assert_no_sentinel_persisted(&page.record)?;
    Ok(())
}

#[test]
fn list_virtual_mfa_devices_second_page_sends_marker_and_stays_redacted() -> TestResult<()> {
    run_with_stack(second_page_body)
}

async fn second_page_body() -> TestResult<()> {
    let catalog_bytes = read_sdk_parity_catalog()?;
    let fields = virtual_mfa_fields(&catalog_bytes)?;
    let (output_marker, input_marker) = marker_fields(&catalog_bytes)?;
    let replay = replay_client_pages()?;
    let sdk_context = context(ENDPOINT, replay.clone()).await?;
    let first = inventory_sdk_services::invoke(
        &sdk_context,
        "iam",
        "ListVirtualMFADevices",
        Value::Map(BTreeMap::new()),
    )
    .await?;
    assert_devices_redacted(&first.record, fields, &[SERIAL_A, SERIAL_B])?;
    assert_no_sentinel_persisted(&first.record)?;
    let Some(ValueRef::Text(marker)) = first.record.root().get_field(output_marker)? else {
        return Err("truncated ListVirtualMFADevices omitted Marker".into());
    };
    if marker != MARKER {
        return Err(format!("first page Marker was {marker:?}; expected {MARKER:?}").into());
    }
    let next_input = Value::Map(BTreeMap::from([(
        Key::Field(input_marker),
        Value::Text(marker.to_owned()),
    )]));
    let second =
        inventory_sdk_services::invoke(&sdk_context, "iam", "ListVirtualMFADevices", next_input)
            .await?;
    assert_request_count(&replay, 2)?;
    assert_request_shape(&replay, 1, SECOND_REQUEST_BODY)?;
    assert_devices_redacted(&second.record, fields, &[])?;
    assert_no_sentinel_persisted(&second.record)?;
    Ok(())
}

#[derive(Clone, Copy)]
struct VirtualMfaFields {
    devices: FieldId,
    serial: FieldId,
    seed: FieldId,
    qr: FieldId,
    enable_date: FieldId,
}

fn virtual_mfa_fields(catalog_bytes: &[u8]) -> TestResult<VirtualMfaFields> {
    let catalog = Catalog::borrow(catalog_bytes)?;
    let service = catalog
        .service("iam")?
        .ok_or("iam is absent from production catalog")?;
    let operation = find_operation(service, "ListVirtualMFADevices")?;
    let (devices, list_target) =
        shape_member_definition(service, operation.output()?, "VirtualMFADevices")?;
    let Target::Shape(list_index) = list_target else {
        return Err("ListVirtualMFADevices VirtualMFADevices is not a modeled list".into());
    };
    let list_shape = service
        .shape(list_index)?
        .ok_or("VirtualMFADevices shape is invalid")?;
    let Some(Target::Shape(device_index)) = list_shape.element()? else {
        return Err("VirtualMFADevices has no structure element".into());
    };
    let device = Target::Shape(device_index);
    Ok(VirtualMfaFields {
        devices,
        serial: shape_member(service, device, "SerialNumber")?,
        seed: shape_member(service, device, "Base32StringSeed")?,
        qr: shape_member(service, device, "QRCodePNG")?,
        enable_date: shape_member(service, device, "EnableDate")?,
    })
}

fn marker_fields(catalog_bytes: &[u8]) -> TestResult<(FieldId, FieldId)> {
    let catalog = Catalog::borrow(catalog_bytes)?;
    let service = catalog
        .service("iam")?
        .ok_or("iam is absent from production catalog")?;
    let operation = find_operation(service, "ListVirtualMFADevices")?;
    Ok((
        shape_member(service, operation.output()?, "Marker")?,
        shape_member(service, operation.input()?, "Marker")?,
    ))
}

fn assert_devices_redacted(
    record: &Record,
    fields: VirtualMfaFields,
    expected_serials: &[&str],
) -> TestResult<()> {
    let devices = record
        .root()
        .get_field(fields.devices)?
        .ok_or("IAM response omitted VirtualMFADevices")?;
    let ValueRef::List(devices) = devices else {
        return Err("VirtualMFADevices was not a list".into());
    };
    let mut serials = Vec::new();
    for device in devices.iter()? {
        let ValueRef::Map(device) = device? else {
            return Err("VirtualMFADevice was not a record".into());
        };
        if device.get_field(fields.seed)?.is_some() {
            return Err("ListVirtualMFADevices persisted Base32StringSeed".into());
        }
        if device.get_field(fields.qr)?.is_some() {
            return Err("ListVirtualMFADevices persisted QRCodePNG".into());
        }
        if device.get_field(fields.enable_date)?.is_none() {
            return Err("ListVirtualMFADevices dropped EnableDate".into());
        }
        let Some(ValueRef::Text(serial)) = device.get_field(fields.serial)? else {
            return Err("ListVirtualMFADevices dropped SerialNumber".into());
        };
        serials.push(serial);
    }
    if serials != expected_serials {
        return Err(format!(
            "VirtualMFADevices rows were {serials:?}; expected {expected_serials:?}"
        )
        .into());
    }
    Ok(())
}

fn assert_no_sentinel_persisted(record: &Record) -> TestResult<()> {
    let bytes = record.as_bytes();
    let needles: [&[u8]; 8] = [
        SEED_A_SENTINEL,
        QR_A_SENTINEL,
        SEED_B_SENTINEL,
        QR_B_SENTINEL,
        SEED_A_BASE64.as_bytes(),
        QR_A_BASE64.as_bytes(),
        SEED_B_BASE64.as_bytes(),
        QR_B_BASE64.as_bytes(),
    ];
    for needle in needles {
        if bytes.windows(needle.len()).any(|window| window == needle) {
            return Err("encoded record contains a seed or QR sentinel".into());
        }
    }
    Ok(())
}

fn assert_request_shape(
    replay: &StaticReplayClient,
    index: usize,
    expected_body: &str,
) -> TestResult<()> {
    let requests: Vec<_> = replay.actual_requests().collect();
    let request = requests
        .get(index)
        .ok_or("SDK did not record the expected request")?;
    if request.method() != "POST" {
        return Err(format!("SDK sent {} instead of POST", request.method()).into());
    }
    let authorization = request
        .headers()
        .get("authorization")
        .ok_or("SDK request omitted Authorization")?;
    if !authorization.starts_with("AWS4-HMAC-SHA256 Credential=sdk-parity-fixture-access-key/")
        || !authorization.contains("/us-east-1/iam/aws4_request")
    {
        return Err(format!("unexpected Authorization header {authorization:?}").into());
    }
    let body = request
        .body()
        .bytes()
        .ok_or("SDK request body was not buffered")?;
    if body != expected_body.as_bytes() {
        return Err(format!(
            "SDK body was {:?}; expected {expected_body:?}",
            String::from_utf8_lossy(body)
        )
        .into());
    }
    Ok(())
}

fn device_rows() -> String {
    format!(
        concat!(
            r#"<member><SerialNumber>{serial_a}</SerialNumber>"#,
            r#"<Base32StringSeed>{seed_a}</Base32StringSeed>"#,
            r#"<QRCodePNG>{qr_a}</QRCodePNG>"#,
            r#"<EnableDate>2026-01-02T03:04:05Z</EnableDate></member>"#,
            r#"<member><SerialNumber>{serial_b}</SerialNumber>"#,
            r#"<Base32StringSeed>{seed_b}</Base32StringSeed>"#,
            r#"<QRCodePNG>{qr_b}</QRCodePNG>"#,
            r#"<EnableDate>2026-02-03T04:05:06Z</EnableDate></member>"#,
        ),
        serial_a = SERIAL_A,
        seed_a = SEED_A_BASE64,
        qr_a = QR_A_BASE64,
        serial_b = SERIAL_B,
        seed_b = SEED_B_BASE64,
        qr_b = QR_B_BASE64,
    )
}

fn list_response(truncated: bool, marker: Option<&str>, devices: &str) -> String {
    let marker = marker.map_or(String::new(), |value| format!("<Marker>{value}</Marker>"));
    format!(
        concat!(
            r#"<ListVirtualMFADevicesResponse xmlns="https://iam.amazonaws.com/doc/2010-05-08/">"#,
            r#"<ListVirtualMFADevicesResult><IsTruncated>{truncated}</IsTruncated>{marker}"#,
            r#"<VirtualMFADevices>{devices}</VirtualMFADevices></ListVirtualMFADevicesResult>"#,
            r#"<ResponseMetadata><RequestId>sdk-parity-fixture</RequestId></ResponseMetadata>"#,
            r#"</ListVirtualMFADevicesResponse>"#,
        ),
        truncated = truncated,
        marker = marker,
        devices = devices,
    )
}

fn fixture_response(body: String) -> TestResult<http::Response<SdkBody>> {
    Ok(http::Response::builder()
        .status(200)
        .header("content-type", "text/xml")
        .header("x-amzn-requestid", "sdk-parity-fixture")
        .body(SdkBody::from(body))?)
}

fn fixture_request(body: &str) -> TestResult<http::Request<SdkBody>> {
    Ok(http::Request::builder()
        .method("POST")
        .uri(format!("{ENDPOINT}/"))
        .body(SdkBody::from(body.to_owned()))?)
}

fn replay_client() -> TestResult<StaticReplayClient> {
    let body = list_response(false, None, &device_rows());
    assert_fixture_needles_present(body.as_bytes())?;
    Ok(StaticReplayClient::new(vec![ReplayEvent::new(
        fixture_request(FIRST_REQUEST_BODY)?,
        fixture_response(body)?,
    )]))
}

fn replay_client_pages() -> TestResult<StaticReplayClient> {
    let first = list_response(true, Some(MARKER), &device_rows());
    assert_fixture_needles_present(first.as_bytes())?;
    let second = list_response(false, None, "");
    Ok(StaticReplayClient::new(vec![
        ReplayEvent::new(
            fixture_request(FIRST_REQUEST_BODY)?,
            fixture_response(first)?,
        ),
        ReplayEvent::new(
            fixture_request(SECOND_REQUEST_BODY)?,
            fixture_response(second)?,
        ),
    ]))
}

// Positive control: the fixture must really carry every base64 secret, or the
// absence checks would pass vacuously.
fn assert_fixture_needles_present(body: &[u8]) -> TestResult<()> {
    let base64_needles = [SEED_A_BASE64, QR_A_BASE64, SEED_B_BASE64, QR_B_BASE64];
    if base64_needles
        .iter()
        .all(|needle| contains_bytes(body, needle.as_bytes()))
    {
        return Ok(());
    }
    Err("IAM fixture does not carry every base64 seed and QR value".into())
}

fn contains_bytes(haystack: &[u8], needle: &[u8]) -> bool {
    haystack
        .windows(needle.len())
        .any(|window| window == needle)
}
