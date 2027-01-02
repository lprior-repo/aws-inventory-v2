#![allow(clippy::panic_in_result_fn)]

use inventory_control::{
    Contract, Error, Id, Job, JobState, MAX_FRAME_BYTES, MAX_PAGE, Options, OptionsSpec, Report,
    ReportFormat, Request, Response, ServiceName,
    protocol::{self, Kind},
};
use proptest::prelude::*;
use sha2::Digest;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

type TestResult<T = ()> = Result<T, Box<dyn std::error::Error + Send + Sync>>;

#[test]
fn contract_changes_for_plan_catalog_and_shard() -> TestResult {
    let first = Contract::new(&[1; 32], &[2; 32], 0, 2)?;
    for other in [
        Contract::new(&[3; 32], &[2; 32], 0, 2)?,
        Contract::new(&[1; 32], &[3; 32], 0, 2)?,
        Contract::new(&[1; 32], &[2; 32], 1, 2)?,
        Contract::new(&[1; 32], &[2; 32], 0, 3)?,
    ] {
        assert_ne!(first, other);
    }
    assert!(Contract::new(&[1; 32], &[2; 32], 0, 0).is_err());
    assert!(Contract::new(&[1; 32], &[2; 32], 2, 2).is_err());
    assert_eq!(first.hex().len(), 64);
    Ok(())
}

#[test]
fn identifiers_are_bounded_and_canonical_at_serde_boundary() -> TestResult {
    for value in ["", "../default", "test/name", "test name", "x\0y", "é"] {
        assert!(ServiceName::parse(value).is_err());
    }
    assert!(ServiceName::parse(&"x".repeat(65)).is_err());
    assert_eq!(
        ServiceName::parse("eu-1.primary_2")?.as_str(),
        "eu-1.primary_2"
    );
    for value in [
        "",
        "00000000-0000-0000-0000-000000000000",
        "ABCDEF00-0000-4000-8000-000000000001",
        "00000000000040008000000000000001",
    ] {
        assert!(Id::parse(value).is_err());
    }
    let id = Id::new();
    let bytes = serde_json::to_vec(&id)?;
    assert_eq!(serde_json::from_slice::<Id>(&bytes)?, id);
    assert!(serde_json::from_str::<Id>("\"not-a-uuid\"").is_err());
    Ok(())
}

#[test]
fn control_limits_preserve_queue_and_lease_progress_margins() -> TestResult {
    Options::new(OptionsSpec::default())?;
    let invalid = [
        OptionsSpec {
            queue_capacity: 0,
            ..OptionsSpec::default()
        },
        OptionsSpec {
            queue_capacity: 4097,
            ..OptionsSpec::default()
        },
        OptionsSpec {
            retained_jobs: 64,
            ..OptionsSpec::default()
        },
        OptionsSpec {
            max_attempts: 11,
            ..OptionsSpec::default()
        },
        OptionsSpec {
            report_bytes: 134_217_729,
            ..OptionsSpec::default()
        },
        OptionsSpec {
            connections: 1,
            ..OptionsSpec::default()
        },
        OptionsSpec {
            clients: 257,
            ..OptionsSpec::default()
        },
        OptionsSpec {
            request_timeout_ms: 0,
            ..OptionsSpec::default()
        },
        OptionsSpec {
            database_timeout_ms: 10_001,
            ..OptionsSpec::default()
        },
        OptionsSpec {
            lease_ms: 15_000,
            ..OptionsSpec::default()
        },
        OptionsSpec {
            lease_ms: 5000,
            database_timeout_ms: 1000,
            poll_ms: 2000,
            ..OptionsSpec::default()
        },
    ];
    for spec in invalid {
        assert!(Options::new(spec).is_err(), "{spec:?}");
    }
    assert!(serde_json::from_str::<OptionsSpec>("{\"connectionz\":4}").is_err());
    Ok(())
}

#[test]
fn requests_reject_hidden_fields_excess_pages_and_control_labels() -> TestResult {
    assert!(serde_json::from_str::<Request>("{\"command\":\"ping\",\"unexpected\":1}").is_err());
    assert!(serde_json::from_str::<Request>("{\"command\":\"drain\",\"unexpected\":1}").is_err());
    assert!(matches!(
        serde_json::from_str::<Request>("{\"command\":\"ping\"}")?,
        Request::Ping {}
    ));
    assert!(matches!(
        serde_json::from_str::<Request>("{\"command\":\"drain\"}")?,
        Request::Drain {}
    ));
    assert!(matches!(
        serde_json::from_str::<Request>("[\"ping\"]")?,
        Request::Ping {}
    ));
    assert!(matches!(
        serde_json::from_str::<Request>("[\"drain\"]")?,
        Request::Drain {}
    ));
    for request in [
        Request::List {
            after: -1,
            limit: 1,
        },
        Request::List { after: 0, limit: 0 },
        Request::Events {
            after: 0,
            limit: 65,
        },
        Request::Prune {
            through: -1,
            limit: 1,
        },
        Request::Submit {
            idempotency_key: Id::new(),
            label: "x\ny".to_owned(),
        },
        Request::Submit {
            idempotency_key: Id::new(),
            label: "x".repeat(129),
        },
    ] {
        assert!(request.validate().is_err());
    }
    Request::Submit {
        idempotency_key: Id::new(),
        label: "one plan, two regions".to_owned(),
    }
    .validate()?;
    Ok(())
}

#[test]
fn report_bound_is_enforced_during_serialization() -> TestResult {
    let value = vec!["large payload".repeat(1024); 16];
    assert!(matches!(
        Report::encode(&value, 1024),
        Err(Error::ReportLimit)
    ));
    let report = Report::encode(&vec!["abc", "def"], 9)?;
    assert_eq!(
        report.bytes(),
        &[0x82_u8, 0x63, b'a', b'b', b'c', 0x63, b'd', b'e', b'f']
    );
    assert!(Report::encode(&vec!["abc", "def"], 8).is_err());
    let decoded: Vec<String> = ciborium::from_reader(report.bytes())?;
    assert_eq!(decoded, vec!["abc".to_owned(), "def".to_owned()]);
    let digest: [u8; 32] = sha2::Sha256::digest(report.bytes()).into();
    assert_eq!(report.sha256(), &digest);
    assert_ne!(report.sha256(), &[0; 32]);
    Ok(())
}

#[test]
fn report_encoders_preserve_exact_limits_byte_digests_and_serializer_errors() -> TestResult {
    use serde::ser::{Error as _, SerializeSeq};
    struct FailsAfterWriting;
    impl serde::Serialize for FailsAfterWriting {
        fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
            let mut sequence = serializer.serialize_seq(Some(1))?;
            sequence.serialize_element("abc")?;
            Err(S::Error::custom("intentional serializer error"))
        }
    }
    let value = ["abc"];
    let json = Report::encode_json(&value, 7)?;
    assert_eq!(json.format(), ReportFormat::Json);
    assert_eq!(json.bytes(), br#"["abc"]"#);
    assert_eq!(
        json.sha256().as_slice(),
        sha2::Sha256::digest(json.bytes()).as_slice()
    );
    assert!(matches!(
        Report::encode_json(&value, 6),
        Err(Error::ReportLimit)
    ));
    assert!(matches!(
        Report::encode_json(&FailsAfterWriting, 7),
        Err(Error::Json(_))
    ));
    assert!(matches!(
        Report::encode(&FailsAfterWriting, 5),
        Err(Error::Cbor(_))
    ));
    assert!(matches!(
        Report::encode_json(&FailsAfterWriting, 2),
        Err(Error::ReportLimit)
    ));
    assert!(matches!(
        Report::encode(&FailsAfterWriting, 2),
        Err(Error::ReportLimit)
    ));
    Ok(())
}

#[test]
fn largest_status_page_fits_one_control_frame() -> TestResult {
    let job = Job {
        id: Id::new(),
        sequence: i64::MAX,
        idempotency_key: Id::new(),
        label: "\\\"".repeat(64),
        state: JobState::Failed,
        attempt: 10,
        cancellation_requested: true,
        submitted_ms: i64::MAX,
        started_ms: Some(i64::MAX),
        finished_ms: Some(i64::MAX),
        error_code: Some("x".repeat(64)),
        report_bytes: 134_217_728,
    };
    let response = Response::Jobs {
        jobs: vec![job; usize::from(MAX_PAGE)],
        next: Some(i64::MAX),
    };
    let encoded = Report::encode_json(&response, u32::try_from(MAX_FRAME_BYTES)?)?;
    assert!(encoded.bytes().len() < MAX_FRAME_BYTES);
    Ok(())
}

#[tokio::test]
async fn frames_survive_byte_at_a_time_delivery() -> TestResult {
    let (mut writer, mut reader) = tokio::io::duplex(1);
    let send = async {
        for byte in protocol::header(Kind::Json, 7)?
            .into_iter()
            .chain(*b"{\"x\":1}")
        {
            writer.write_all(&[byte]).await?;
        }
        Ok::<_, Box<dyn std::error::Error + Send + Sync>>(())
    };
    let receive = async {
        let frame = protocol::read(&mut reader).await?;
        assert_eq!(frame.kind, Kind::Json);
        assert_eq!(frame.body, b"{\"x\":1}");
        Ok::<_, Box<dyn std::error::Error + Send + Sync>>(())
    };
    let (left, right) = tokio::join!(send, receive);
    left?;
    right?;
    Ok(())
}

#[tokio::test]
async fn truncated_frames_fail_without_deserializing_prefixes() -> TestResult {
    for delivered in [0_usize, 4, 11, 12, 13, 16] {
        let mut bytes = protocol::header(Kind::Json, 8)?.to_vec();
        bytes.extend_from_slice(b"12345678");
        bytes.truncate(delivered);
        let mut reader = bytes.as_slice();
        assert!(protocol::read(&mut reader).await.is_err());
    }
    let mut reader = b"IWC1\x01\x00\x00\x00\xff\xff\xff\xff".as_slice();
    assert!(matches!(
        protocol::read(&mut reader).await,
        Err(Error::Protocol(_))
    ));
    assert_eq!(
        reader.read_u8().await.err().map(|e| e.kind()),
        Some(std::io::ErrorKind::UnexpectedEof)
    );
    Ok(())
}

#[test]
fn header_rejects_unknown_flags_tags_versions_and_nonempty_end() -> TestResult {
    for offset in 0..8 {
        let mut header = protocol::header(Kind::Json, 0)?;
        if let Some(byte) = header.get_mut(offset) {
            *byte = 255;
        }
        assert!(protocol::decode_header(&header).is_err());
    }
    assert!(protocol::header(Kind::End, 1).is_err());
    assert!(protocol::header(Kind::Data, MAX_FRAME_BYTES.saturating_add(1)).is_err());
    Ok(())
}

proptest! {
    #[test]
    fn arbitrary_prefixes_never_accept_excessive_body_lengths(bytes in any::<[u8;12]>()) {
        if let Ok((kind,length))=protocol::decode_header(&bytes) {
            prop_assert!(length<=MAX_FRAME_BYTES);
            prop_assert!(kind!=Kind::End || length==0);
            let encoded=protocol::header(kind,length).map_err(|e|TestCaseError::fail(e.to_string()))?;
            prop_assert_eq!(encoded,bytes);
        }
    }

    #[test]
    fn all_bounded_payload_lengths_round_trip(length in 0_usize..=MAX_FRAME_BYTES,tag in 0_u8..2) {
        let kind=if tag==0{Kind::Json}else{Kind::Data};
        let encoded=protocol::header(kind,length).map_err(|e|TestCaseError::fail(e.to_string()))?;
        let decoded=protocol::decode_header(&encoded).map_err(|e|TestCaseError::fail(e.to_string()))?;
        prop_assert_eq!(decoded,(kind,length));
    }
}

#[test]
fn control_unit_variants_accept_old_sequence_and_new_map_forms() -> TestResult {
    assert!(matches!(
        serde_json::from_str::<Request>("{\"command\":\"ping\"}")?,
        Request::Ping {}
    ));
    assert!(matches!(
        serde_json::from_str::<Request>("[\"ping\"]")?,
        Request::Ping {}
    ));
    assert!(matches!(
        serde_json::from_str::<Request>("[\"drain\"]")?,
        Request::Drain {}
    ));
    assert!(serde_json::from_str::<Request>("[\"ping\",1]").is_err());
    assert!(serde_json::from_str::<Request>("[\"drain\",{}]").is_err());
    assert!(serde_json::from_str::<Request>("{\"command\":\"ping\",\"ping\":{}}").is_err());
    Ok(())
}
