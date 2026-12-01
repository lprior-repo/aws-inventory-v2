#![forbid(unsafe_code)]

use std::collections::BTreeMap;
use std::error::Error;
use std::time::Duration;

use aws_credential_types::Credentials;
use aws_credential_types::provider::SharedCredentialsProvider;
use aws_smithy_http_client::test_util::{ReplayEvent, StaticReplayClient};
use aws_smithy_types::body::SdkBody;
use aws_types::region::Region;
use inventory_core::catalog::{Catalog, Target};
use inventory_core::record::{FieldId, Record, Value, ValueRef};
use inventory_sdk_runtime::{Context, ContextOptions, SharedHttpClient};
use tokio_util::sync::CancellationToken;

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

type TestResult<T> = Result<T, Box<dyn Error>>;

#[tokio::test]
async fn list_virtual_mfa_devices_drops_seed_and_qr_before_record_persistence() -> TestResult<()> {
    let catalog_bytes = read_sdk_parity_catalog()?;
    let fields = virtual_mfa_fields(&catalog_bytes)?;
    let replay = replay_client()?;
    let sdk_context = context(replay.clone()).await?;
    let page = inventory_sdk_services::invoke(
        &sdk_context,
        "iam",
        "ListVirtualMFADevices",
        Value::Map(BTreeMap::new()),
    )
    .await?;
    assert_request_count(&replay, 1)?;
    assert_devices_redacted(&page.record, fields)?;
    assert_no_sentinel_persisted(&page.record)?;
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

fn assert_devices_redacted(record: &Record, fields: VirtualMfaFields) -> TestResult<()> {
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
    if serials != [SERIAL_A, SERIAL_B] {
        return Err(format!("VirtualMFADevices rows were {serials:?}; expected both rows").into());
    }
    Ok(())
}

fn assert_no_sentinel_persisted(record: &Record) -> TestResult<()> {
    let bytes = record.as_bytes();
    let needles: [&[u8]; 6] = [
        SEED_A_SENTINEL,
        QR_A_SENTINEL,
        SEED_B_SENTINEL,
        QR_B_SENTINEL,
        SEED_A_BASE64.as_bytes(),
        QR_B_BASE64.as_bytes(),
    ];
    for needle in needles {
        if bytes.windows(needle.len()).any(|window| window == needle) {
            return Err("encoded record contains a seed or QR sentinel".into());
        }
    }
    Ok(())
}

fn replay_client() -> TestResult<StaticReplayClient> {
    let body = format!(
        concat!(
            r#"<ListVirtualMFADevicesResponse xmlns="https://iam.amazonaws.com/doc/2010-05-08/">"#,
            r#"<ListVirtualMFADevicesResult><IsTruncated>false</IsTruncated>"#,
            r#"<VirtualMFADevices>"#,
            r#"<member><SerialNumber>{serial_a}</SerialNumber>"#,
            r#"<Base32StringSeed>{seed_a}</Base32StringSeed>"#,
            r#"<QRCodePNG>{qr_a}</QRCodePNG>"#,
            r#"<EnableDate>2026-01-02T03:04:05Z</EnableDate></member>"#,
            r#"<member><SerialNumber>{serial_b}</SerialNumber>"#,
            r#"<Base32StringSeed>{seed_b}</Base32StringSeed>"#,
            r#"<QRCodePNG>{qr_b}</QRCodePNG>"#,
            r#"<EnableDate>2026-02-03T04:05:06Z</EnableDate></member>"#,
            r#"</VirtualMFADevices></ListVirtualMFADevicesResult>"#,
            r#"<ResponseMetadata><RequestId>sdk-parity-fixture</RequestId></ResponseMetadata>"#,
            r#"</ListVirtualMFADevicesResponse>"#,
        ),
        serial_a = SERIAL_A,
        seed_a = SEED_A_BASE64,
        qr_a = QR_A_BASE64,
        serial_b = SERIAL_B,
        seed_b = SEED_B_BASE64,
        qr_b = QR_B_BASE64,
    );
    let response = http::Response::builder()
        .status(200)
        .header("content-type", "text/xml")
        .header("x-amzn-requestid", "sdk-parity-fixture")
        .body(SdkBody::from(body))?;
    let request = http::Request::builder()
        .method("POST")
        .uri(format!("{ENDPOINT}/"))
        .body(SdkBody::from(
            "Action=ListVirtualMFADevices&Version=2010-05-08",
        ))?;
    Ok(StaticReplayClient::new(vec![ReplayEvent::new(
        request, response,
    )]))
}

async fn context(replay: StaticReplayClient) -> TestResult<Context> {
    let credentials = Credentials::new(
        "sdk-parity-fixture-access-key",
        "sdk-parity-fixture-secret",
        None,
        None,
        "sdk-parity-fixture",
    );
    Ok(Context::new(ContextOptions {
        region: Region::new("us-east-1"),
        endpoint_url: Some(String::from(ENDPOINT)),
        credentials_provider: SharedCredentialsProvider::new(credentials),
        credential_scope: String::from("sdk-parity-fixture"),
        timeout: Duration::from_secs(2),
        max_body_bytes: 1_048_576,
        cancellation: CancellationToken::new(),
        statistics: None,
        http_client: Some(SharedHttpClient::new(replay)),
    })
    .await?)
}

fn assert_request_count(replay: &StaticReplayClient, expected: usize) -> TestResult<()> {
    let actual = replay.actual_requests().count();
    if actual != expected {
        return Err(format!("SDK made {actual} requests; expected {expected}").into());
    }
    replay.assert_requests_match(&[]);
    Ok(())
}

fn read_sdk_parity_catalog() -> TestResult<Vec<u8>> {
    let path = std::env::var_os("SDK_PARITY_CATALOG")
        .ok_or("SDK_PARITY_CATALOG must name the exact current compiled catalog")?;
    Ok(std::fs::read(path)?)
}

fn shape_member(
    service: inventory_core::catalog::Service<'_>,
    target: Target,
    member_name: &str,
) -> TestResult<FieldId> {
    Ok(shape_member_definition(service, target, member_name)?.0)
}

fn shape_member_definition(
    service: inventory_core::catalog::Service<'_>,
    target: Target,
    member_name: &str,
) -> TestResult<(FieldId, Target)> {
    let Target::Shape(index) = target else {
        return Err("operation shape unexpectedly refers to a prelude type".into());
    };
    let shape = service
        .shape(index)?
        .ok_or("operation shape index is invalid")?;
    shape
        .members()?
        .try_fold(None, |found, member| -> TestResult<_> {
            let member = member?;
            Ok(if member.name()? == member_name {
                Some((member.id, member.target))
            } else {
                found
            })
        })?
        .ok_or_else(|| format!("catalog shape has no {member_name} member").into())
}

fn find_operation<'a>(
    service: inventory_core::catalog::Service<'a>,
    name: &str,
) -> TestResult<inventory_core::catalog::Operation<'a>> {
    service
        .operations()?
        .try_fold(None, |found, operation| -> TestResult<_> {
            let operation = operation?;
            Ok(if operation.name()? == name {
                Some(operation)
            } else {
                found
            })
        })?
        .ok_or_else(|| format!("{name} is absent from production catalog").into())
}
