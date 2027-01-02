#![allow(
    warnings,
    clippy::all,
    clippy::panic_in_result_fn,
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::as_conversions,
    clippy::string_slice,
    clippy::panic,
    clippy::let_underscore_must_use,
    reason = "integration tests are checked for behavior, not production lint policy"
)]

use super::*;
use crate::model_credentials::RoleCredentialsOptions;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

fn role() -> RoleCredentialsOptions {
    RoleCredentialsOptions {
        role_arn: "arn:aws:iam::123456789012:role/inventory/Reader".to_owned(),
        sts_region: "us-east-2".to_owned(),
        session_name: "inventory-session".to_owned(),
        external_id: Some("private-external-id".to_owned()),
        duration_seconds: 3_600,
    }
}

#[test]
fn given_role_options_when_validated_then_invalid_arns_and_sessions_are_rejected() -> TestResult {
    role().validate()?;
    for arn in [
        "arn:aws:s3::123456789012:role/Reader",
        "arn:aws:iam:us-east-1:123456789012:role/Reader",
        "arn:aws:iam::123:role/Reader",
        "arn:aws:iam::123456789012:role/../Reader",
        "arn:aws:iam::123456789012:user/Reader",
        "arn:invalid:iam::123456789012:role/Reader",
    ] {
        assert!(
            RoleCredentialsOptions {
                role_arn: arn.to_owned(),
                ..role()
            }
            .validate()
            .is_err()
        );
    }
    for duration in [0, 899, 3_601] {
        assert!(
            RoleCredentialsOptions {
                duration_seconds: duration,
                ..role()
            }
            .validate()
            .is_err()
        );
    }
    assert!(
        RoleCredentialsOptions {
            session_name: "x".to_owned(),
            ..role()
        }
        .validate()
        .is_err()
    );
    assert!(!format!("{:?}", role()).contains("private-external-id"));
    Ok(())
}

#[test]
fn given_a_role_partition_when_the_sts_region_belongs_elsewhere_then_it_is_rejected() {
    let accepted = |partition: &str, region: &str| {
        RoleCredentialsOptions {
            role_arn: format!("arn:{partition}:iam::123456789012:role/Reader"),
            sts_region: region.to_owned(),
            ..role()
        }
        .validate()
        .is_ok()
    };
    let homes = [
        ("aws", "us-east-2"),
        ("aws-cn", "cn-north-1"),
        ("aws-us-gov", "us-gov-west-1"),
        ("aws-iso", "us-iso-east-1"),
        ("aws-iso-b", "us-isob-east-1"),
        ("aws-iso-e", "eu-isoe-west-1"),
        ("aws-iso-f", "us-isof-south-1"),
        ("aws-eusc", "eusc-de-east-1"),
    ];
    for (partition, home) in homes {
        for (_, region) in homes {
            assert_eq!(
                accepted(partition, region),
                region == home,
                "{partition} {region}"
            );
        }
    }
}

#[test]
fn given_an_iam_path_when_validated_then_printable_prefixes_pass_and_role_names_stay_strict() {
    let accepted = |path: &str| {
        RoleCredentialsOptions {
            role_arn: format!("arn:aws:iam::123456789012:role/{path}"),
            ..role()
        }
        .validate()
        .is_ok()
    };
    for path in ["Reader", "team!a/ops:$1/Reader", "a~b/Reader"] {
        assert!(accepted(path), "{path}");
    }
    for path in [
        "",
        "team/",
        "team//Reader",
        "team/../Reader",
        "te am/Reader",
        "team/Rea!der",
        "te\u{e9}m/Reader",
    ] {
        assert!(!accepted(path), "{path}");
    }
}

#[tokio::test]
async fn given_a_refresh_margin_that_consumes_the_role_session_when_loading_then_it_is_rejected() {
    let base = SdkConfig::builder().build();
    let load = |refresh_seconds| {
        let role = RoleCredentialsOptions {
            duration_seconds: 900,
            ..role()
        };
        let base_copy = base.clone();
        async move {
            ProfileCredentials::load_role(
                &base_copy,
                &role,
                CredentialCacheOptions {
                    refresh_before_expiry: Duration::from_secs(refresh_seconds),
                    ..Default::default()
                },
            )
            .await
        }
    };
    for refresh_seconds in [841, 900] {
        assert!(matches!(
            load(refresh_seconds).await,
            Err(CredentialError::InvalidCacheOptions)
        ));
    }
    assert!(matches!(
        load(840).await,
        Err(CredentialError::MissingProvider)
    ));
}

#[tokio::test]
async fn given_missing_sdk_time_source_when_building_role_then_dependency_panic_is_prevented()
-> TestResult {
    let base = SdkConfig::builder()
        .region(Region::new("us-east-2"))
        .credentials_provider(SharedCredentialsProvider::new(credentials(None)))
        .build();
    assert!(matches!(
        ProfileCredentials::load_role(&base, &role(), CredentialCacheOptions::default()).await,
        Err(CredentialError::MissingTimeSource)
    ));
    Ok(())
}

#[tokio::test]
async fn given_two_explicit_roles_when_resolved_then_sts_is_lazy_regional_and_source_credentials_are_shared()
-> TestResult {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
    let endpoint = format!("http://{}", listener.local_addr()?);
    let provider = TestProvider::new(Mode::Success(credentials(None)));
    let config = aws_config::defaults(aws_config::BehaviorVersion::latest())
        .region(Region::new("us-west-2"))
        .credentials_provider(provider.clone())
        .endpoint_url(endpoint)
        .load()
        .await;
    let source = ProfileCredentials::from_config(config)?;
    let base = source.source_config();
    let first =
        ProfileCredentials::load_role(&base, &role(), CredentialCacheOptions::default()).await?;
    let second_role = RoleCredentialsOptions {
        role_arn: "arn:aws:iam::123456789013:role/Reader".to_owned(),
        ..role()
    };
    let second =
        ProfileCredentials::load_role(&base, &second_role, CredentialCacheOptions::default())
            .await?;
    assert_eq!(provider.calls(), 0);
    assert_eq!(first.region(), "us-east-2");
    let server = tokio::spawn(async move { serve(listener, 2).await });
    let (left, right) = tokio::join!(first.resolve(), second.resolve());
    let captured = tokio::time::timeout(Duration::from_secs(5), server).await???;
    left?;
    right?;
    assert_eq!(provider.calls(), 1);
    assert_eq!(captured.len(), 2);
    for request in captured {
        assert!(request.contains("/us-east-2/sts/aws4_request"));
        assert!(request.contains("Action=AssumeRole"));
        assert!(request.contains("DurationSeconds=3600"));
        assert!(request.contains("ExternalId=private-external-id"));
        assert!(request.contains("RoleSessionName=inventory-session"));
    }
    first.resolve().await?;
    second.resolve().await?;
    assert_eq!(provider.calls(), 1);
    Ok(())
}

async fn serve(
    listener: tokio::net::TcpListener,
    count: usize,
) -> Result<Vec<String>, Box<dyn Error + Send + Sync>> {
    let mut requests = Vec::new();
    for _ in 0..count {
        let (mut socket, _) =
            tokio::time::timeout(Duration::from_secs(4), listener.accept()).await??;
        let request = read_request(&mut socket).await?;
        requests.push(request);
        let body = r#"<AssumeRoleResponse xmlns="https://sts.amazonaws.com/doc/2011-06-15/"><AssumeRoleResult><Credentials><AccessKeyId>ASSUMEDACCESS</AccessKeyId><SecretAccessKey>assumed-secret</SecretAccessKey><SessionToken>assumed-token</SessionToken><Expiration>2100-01-01T00:00:00Z</Expiration></Credentials><AssumedRoleUser><Arn>arn:aws:sts::123456789012:assumed-role/Reader/inventory-session</Arn><AssumedRoleId>AROAEXAMPLE:inventory-session</AssumedRoleId></AssumedRoleUser></AssumeRoleResult><ResponseMetadata><RequestId>fixture-request</RequestId></ResponseMetadata></AssumeRoleResponse>"#;
        let response = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: text/xml\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
        socket.write_all(response.as_bytes()).await?;
        socket.shutdown().await?;
    }
    Ok(requests)
}

async fn read_request(
    socket: &mut tokio::net::TcpStream,
) -> Result<String, Box<dyn Error + Send + Sync>> {
    let mut bytes = Vec::new();
    let mut buffer = [0_u8; 1_024];
    for _ in 0..64 {
        let read = tokio::time::timeout(Duration::from_secs(3), socket.read(&mut buffer)).await??;
        if read == 0 {
            return Err("request ended early".into());
        }
        bytes.extend_from_slice(buffer.get(..read).ok_or("read bound")?);
        if let Some(header_end) = bytes.windows(4).position(|value| value == b"\r\n\r\n") {
            let head = std::str::from_utf8(bytes.get(..header_end).ok_or("header bound")?)?;
            let content_length = head
                .lines()
                .filter_map(|line| line.split_once(':'))
                .find(|(name, _)| name.eq_ignore_ascii_case("content-length"))
                .map(|(_, value)| value.trim().parse::<usize>())
                .transpose()?;
            let length = match content_length {
                Some(length) => length,
                None => 0,
            };
            if bytes.len() >= header_end.saturating_add(4).saturating_add(length) {
                return Ok(String::from_utf8(bytes)?);
            }
        }
    }
    Err("request bound exceeded".into())
}
