use std::collections::BTreeMap;

use inventory_core::catalog::Catalog;
use inventory_core::record::{Key, MemberExclusions, Value};
use serde_json::{Value as Json, json};

use super::{decode_payload, decode_root};
use crate::Services;
use crate::decode::{DecodeContext, DecodeError};
use crate::ir::{MemberIr, ServiceIr, ShapeIr, ShapeKind};

type TestResult<T> = Result<T, Box<dyn std::error::Error>>;

static CATALOG: std::sync::LazyLock<Result<Vec<u8>, String>> = std::sync::LazyLock::new(|| {
    let path =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../catalog/aws-api.catalog");
    std::fs::read(path).map_err(|error| error.to_string())
});

fn services() -> TestResult<Services> {
    let bytes = CATALOG.as_ref().map_err(String::as_str)?;
    Ok(Services::new(Catalog::open(bytes)?)?)
}

fn shape<'a>(service: &'a ServiceIr, name: &str) -> TestResult<&'a ShapeIr> {
    let suffix = format!("#{name}");
    service
        .shapes
        .iter()
        .find(|shape| shape.name.as_ref() == name || shape.name.ends_with(&suffix))
        .ok_or_else(|| format!("shape {name} absent").into())
}

fn member<'a>(service: &'a ServiceIr, owner: &str, name: &str) -> TestResult<&'a MemberIr> {
    shape(service, owner)?
        .member_by_name(name)
        .map(|(_, member)| member)
        .ok_or_else(|| format!("member {owner}.{name} absent").into())
}

fn render(service: &ServiceIr, shape: Option<&ShapeIr>, value: &Value) -> TestResult<Json> {
    Ok(match value {
        Value::Null => Json::Null,
        Value::Bool(value) => json!(value),
        Value::Int(value) => json!(value),
        Value::Float(value) if value.to_f64().is_finite() => json!(value.to_f64()),
        Value::Float(value) => json!(value.to_f64().to_string()),
        Value::Text(value) => json!(value),
        Value::Bytes(value) => json!({ "$bytes": value }),
        Value::Time(value) => json!(format!("{}:{}", value.seconds(), value.nanoseconds())),
        Value::List(items) => {
            let element = match shape.map(|shape| &shape.kind) {
                Some(ShapeKind::List(list)) => Some(service.shape(list.element.target)?),
                _ => None,
            };
            Json::Array(
                items
                    .iter()
                    .map(|item| render(service, element, item))
                    .collect::<TestResult<_>>()?,
            )
        }
        Value::Map(entries) => render_map(service, shape, entries)?,
    })
}

fn render_map(
    service: &ServiceIr,
    shape: Option<&ShapeIr>,
    entries: &BTreeMap<Key, Value>,
) -> TestResult<Json> {
    let mut object = serde_json::Map::new();
    for (key, value) in entries {
        let (name, target) = match (key, shape) {
            (Key::Field(field), Some(shape)) => {
                let (_, member) = shape.member_by_field(*field).ok_or("unknown field")?;
                (member.name.to_string(), Some(service.shape(member.target)?))
            }
            (Key::Name(name), Some(shape)) => match &shape.kind {
                ShapeKind::Map(map) => (name.clone(), Some(service.shape(map.value.target)?)),
                _ => (name.clone(), None),
            },
            (Key::Name(name), None) => (name.clone(), None),
            (Key::Field(_), None) => return Err("field key outside a modeled shape".into()),
        };
        object.insert(name, render(service, target, value)?);
    }
    Ok(Json::Object(object))
}

fn root_with(
    service: &ServiceIr,
    operation: &str,
    exclusions: MemberExclusions,
    body: &str,
) -> TestResult<Result<Json, DecodeError>> {
    let operation = service.operation(operation).ok_or("operation absent")?;
    let context = DecodeContext::new(service, exclusions);
    match decode_root(&context, operation, body.as_bytes()) {
        Ok(fields) => Ok(Ok(render_map(
            service,
            Some(service.shape(operation.output)?),
            &fields,
        )?)),
        Err(error) => Ok(Err(error)),
    }
}

fn root(service: &ServiceIr, operation: &str, body: &str) -> TestResult<Json> {
    Ok(root_with(service, operation, MemberExclusions::default(), body)?.map_err(Box::new)?)
}

fn root_error(service: &ServiceIr, operation: &str, body: &str) -> TestResult<String> {
    match root_with(service, operation, MemberExclusions::default(), body)? {
        Ok(value) => Err(format!("decoded {value}").into()),
        Err(error) => Ok(error.to_string()),
    }
}

fn payload(
    service: &ServiceIr,
    owner: &str,
    name: &str,
    body: &str,
) -> TestResult<Result<Option<Json>, DecodeError>> {
    let member = member(service, owner, name)?;
    let context = DecodeContext::new(service, MemberExclusions::default());
    match decode_payload(&context, member, body.as_bytes()) {
        Ok(Some(value)) => Ok(Ok(Some(render(
            service,
            Some(service.shape(member.target)?),
            &value,
        )?))),
        Ok(None) => Ok(Ok(None)),
        Err(error) => Ok(Err(error)),
    }
}

fn at<'a>(value: &'a Json, pointer: &str) -> TestResult<&'a Json> {
    value
        .pointer(pointer)
        .ok_or_else(|| format!("{pointer} absent in {value}").into())
}

const DESCRIBE_TABLE: &str = r#"{"Table":{"AttributeDefinitions":[{"AttributeName":"pk","AttributeType":"S"}],
"TableName":"orders","KeySchema":[{"AttributeName":"pk","KeyType":"HASH"}],"TableStatus":"ACTIVE",
"CreationDateTime":1.700000000123E9,
"ProvisionedThroughput":{"LastIncreaseDateTime":1700000100,"NumberOfDecreasesToday":0,"ReadCapacityUnits":5,"WriteCapacityUnits":7},
"TableSizeBytes":9007199254740993,"ItemCount":42,
"TableArn":"arn:aws:dynamodb:us-east-1:123456789012:table\/orders",
"TableId":"c0ffee","BillingModeSummary":null,"FutureMember":{"a":[1,{"b":null}]},
"DeletionProtectionEnabled":false}}"#;

#[test]
fn dynamodb_list_tables_decodes_names_and_token() -> TestResult<()> {
    let services = services()?;
    let dynamodb = services.get("dynamodb")?;
    let body = r#"{"TableNames":["orders","caf\u00e9"],"LastEvaluatedTableName":"caf\u00e9"}"#;
    assert_eq!(
        root(dynamodb, "ListTables", body)?,
        json!({"TableNames": ["orders", "café"], "LastEvaluatedTableName": "café"})
    );
    assert_eq!(root(dynamodb, "ListTables", "")?, json!({}));
    assert_eq!(root(dynamodb, "ListTables", " \r\n\t")?, json!({}));
    assert_eq!(root(dynamodb, "ListTables", "{}")?, json!({}));
    assert_eq!(
        root(dynamodb, "ListTables", r#"{"TableNames":[],"__type":"x"}"#)?,
        json!({"TableNames": []})
    );
    assert_eq!(
        root(dynamodb, "ListTables", r#"{"TableNames":["a"],"TableNames":["b"]}"#)?,
        json!({"TableNames": ["b"]})
    );
    Ok(())
}

#[test]
fn dynamodb_describe_table_decodes_nested_numbers_and_timestamps() -> TestResult<()> {
    let services = services()?;
    let dynamodb = services.get("dynamodb")?;
    let decoded = root(dynamodb, "DescribeTable", DESCRIBE_TABLE)?;
    let expected = [
        ("/Table/TableName", json!("orders")),
        ("/Table/TableStatus", json!("ACTIVE")),
        ("/Table/CreationDateTime", json!("1700000000:123000144")),
        ("/Table/TableSizeBytes", json!(9_007_199_254_740_993_i64)),
        ("/Table/ItemCount", json!(42)),
        (
            "/Table/TableArn",
            json!("arn:aws:dynamodb:us-east-1:123456789012:table/orders"),
        ),
        ("/Table/DeletionProtectionEnabled", json!(false)),
        ("/Table/KeySchema/0/AttributeName", json!("pk")),
        ("/Table/KeySchema/0/KeyType", json!("HASH")),
        ("/Table/AttributeDefinitions/0/AttributeType", json!("S")),
        (
            "/Table/ProvisionedThroughput/LastIncreaseDateTime",
            json!("1700000100:0"),
        ),
        ("/Table/ProvisionedThroughput/NumberOfDecreasesToday", json!(0)),
        ("/Table/ProvisionedThroughput/ReadCapacityUnits", json!(5)),
        ("/Table/ProvisionedThroughput/WriteCapacityUnits", json!(7)),
    ];
    for (pointer, value) in expected {
        assert_eq!(at(&decoded, pointer)?, &value, "{pointer}");
    }
    for absent in ["/Table/BillingModeSummary", "/Table/FutureMember"] {
        assert!(decoded.pointer(absent).is_none(), "{absent}");
    }
    Ok(())
}

#[test]
fn ecs_describe_clusters_decodes_aws_json_1_1() -> TestResult<()> {
    let services = services()?;
    let ecs = services.get("ecs")?;
    let body = r#"{"clusters":[{"clusterArn":"arn:aws:ecs:us-east-1:1:cluster/main","clusterName":"main",
"status":"ACTIVE","registeredContainerInstancesCount":3,"runningTasksCount":12,"pendingTasksCount":-0,
"activeServicesCount":2,"statistics":[{"name":"runningEC2TasksCount","value":"4"}],
"tags":[{"key":"team","value":"core"}],"settings":[{"name":"containerInsights","value":"enabled"}],
"capacityProviders":["FARGATE","FARGATE_SPOT"]}],
"failures":[{"arn":"arn:aws:ecs:us-east-1:1:cluster/gone","reason":"MISSING"}]}"#;
    let decoded = root(ecs, "DescribeClusters", body)?;
    let expected = [
        ("/clusters/0/clusterName", json!("main")),
        ("/clusters/0/registeredContainerInstancesCount", json!(3)),
        ("/clusters/0/runningTasksCount", json!(12)),
        ("/clusters/0/pendingTasksCount", json!(0)),
        ("/clusters/0/statistics/0/value", json!("4")),
        ("/clusters/0/tags/0/key", json!("team")),
        ("/clusters/0/settings/0/name", json!("containerInsights")),
        ("/clusters/0/capacityProviders", json!(["FARGATE", "FARGATE_SPOT"])),
        ("/failures/0/reason", json!("MISSING")),
    ];
    for (pointer, value) in expected {
        assert_eq!(at(&decoded, pointer)?, &value, "{pointer}");
    }
    Ok(())
}

#[test]
fn nested_always_emitted_members_absent_on_the_wire_are_filled() -> TestResult<()> {
    let services = services()?;
    let ecs = services.get("ecs")?;
    let cluster = shape(ecs, "Cluster")?;
    let emitted = cluster
        .always_emitted
        .iter()
        .filter_map(|position| cluster.member(*position))
        .map(|member| member.name.as_ref())
        .collect::<Vec<_>>();
    assert!(emitted.contains(&"runningTasksCount"), "{emitted:?}");
    let decoded = root(ecs, "DescribeClusters", r#"{"clusters":[{"clusterName":"main"}]}"#)?;
    for name in ["runningTasksCount", "pendingTasksCount", "activeServicesCount"] {
        assert_eq!(at(&decoded, &format!("/clusters/0/{name}"))?, &json!(0), "{name}");
    }
    assert!(decoded.pointer("/clusters/0/status").is_none());
    let field = member(ecs, "Cluster", "runningTasksCount")?.field;
    let excluded = root_with(
        ecs,
        "DescribeClusters",
        MemberExclusions::new([field])?,
        r#"{"clusters":[{"clusterName":"main","runningTasksCount":4}]}"#,
    )??;
    assert!(excluded.pointer("/clusters/0/runningTasksCount").is_none());
    assert_eq!(at(&excluded, "/clusters/0/pendingTasksCount")?, &json!(0));
    Ok(())
}

#[test]
fn lambda_list_functions_uses_rest_json_names_and_nested_maps() -> TestResult<()> {
    let services = services()?;
    let lambda = services.get("lambda")?;
    let body = r#"{"Functions":[{"FunctionName":"resize","FunctionArn":"arn:aws:lambda:us-east-1:1:function:resize",
"Runtime":"provided.al2023","CodeSize":1048576,"Timeout":30,"MemorySize":512,
"LastModified":"2024-05-01T10:00:00.000+0000",
"Environment":{"Variables":{"STAGE":"prod","EMPTY":"","quo\"te":"line\nbreak"}},
"VpcConfig":{"SubnetIds":["subnet-1"],"SecurityGroupIds":[],"VpcId":"vpc-1","Ipv6AllowedForDualStack":false},
"Layers":[{"Arn":"arn:aws:lambda:us-east-1:1:layer:base:3","CodeSize":77}],
"TracingConfig":{"Mode":"PassThrough"},"Architectures":["arm64"],"EphemeralStorage":{"Size":512}}],
"NextMarker":"next"}"#;
    let decoded = root(lambda, "ListFunctions", body)?;
    let expected = [
        ("/NextMarker", json!("next")),
        ("/Functions/0/FunctionName", json!("resize")),
        ("/Functions/0/CodeSize", json!(1_048_576)),
        ("/Functions/0/Timeout", json!(30)),
        ("/Functions/0/LastModified", json!("2024-05-01T10:00:00.000+0000")),
        (
            "/Functions/0/Environment/Variables",
            json!({"STAGE": "prod", "EMPTY": "", "quo\"te": "line\nbreak"}),
        ),
        ("/Functions/0/VpcConfig/SubnetIds", json!(["subnet-1"])),
        ("/Functions/0/VpcConfig/SecurityGroupIds", json!([])),
        ("/Functions/0/VpcConfig/Ipv6AllowedForDualStack", json!(false)),
        ("/Functions/0/Layers/0/CodeSize", json!(77)),
        ("/Functions/0/TracingConfig/Mode", json!("PassThrough")),
        ("/Functions/0/Architectures", json!(["arm64"])),
        ("/Functions/0/EphemeralStorage/Size", json!(512)),
    ];
    for (pointer, value) in expected {
        assert_eq!(at(&decoded, pointer)?, &value, "{pointer}");
    }
    Ok(())
}

#[test]
fn rest_json_matches_json_names_and_epoch_or_string_timestamps() -> TestResult<()> {
    let services = services()?;
    let mediaconvert = services.get("mediaconvert")?;
    let body = r#"{"queues":[{"name":"Default","createdAt":1700000000,"lastUpdated":"1700000001.5",
"reservationPlan":{"reservedSlots":2,"purchasedAt":-1.5},"Name":"ignored"}],
"nextToken":"t","NextToken":"ignored","totalConcurrentJobs":9}"#;
    let decoded = root(mediaconvert, "ListQueues", body)?;
    let expected = [
        ("/NextToken", json!("t")),
        ("/TotalConcurrentJobs", json!(9)),
        ("/Queues/0/Name", json!("Default")),
        ("/Queues/0/CreatedAt", json!("1700000000:0")),
        ("/Queues/0/LastUpdated", json!("1700000001:500000000")),
        ("/Queues/0/ReservationPlan/ReservedSlots", json!(2)),
        ("/Queues/0/ReservationPlan/PurchasedAt", json!("-2:500000000")),
    ];
    for (pointer, value) in expected {
        assert_eq!(at(&decoded, pointer)?, &value, "{pointer}");
    }
    Ok(())
}

#[test]
fn dynamodb_get_item_decodes_every_attribute_value_variant() -> TestResult<()> {
    let services = services()?;
    let dynamodb = services.get("dynamodb")?;
    let body = r#"{"Item":{"s":{"S":"text"},"n":{"N":"12.50"},"b":{"B":"aGVsbG8="},
"ss":{"SS":["a","b"]},"bs":{"BS":["AQI=",""]},"null":{"NULL":true},"bool":{"BOOL":false},
"m":{"M":{"inner":{"L":[{"N":"1"},{"M":{}},{"S":"x","B":null,"__type":"ignored"}]}}}},
"ConsumedCapacity":{"TableName":"orders","CapacityUnits":0.5,"Table":{"CapacityUnits":1}}}"#;
    let decoded = root(dynamodb, "GetItem", body)?;
    let expected = [
        ("/Item/s", json!({"S": "text"})),
        ("/Item/n", json!({"N": "12.50"})),
        ("/Item/b", json!({"B": {"$bytes": [104, 101, 108, 108, 111]}})),
        ("/Item/ss", json!({"SS": ["a", "b"]})),
        ("/Item/bs", json!({"BS": [{"$bytes": [1, 2]}, {"$bytes": []}]})),
        ("/Item/null", json!({"NULL": true})),
        ("/Item/bool", json!({"BOOL": false})),
        (
            "/Item/m",
            json!({"M": {"inner": {"L": [{"N": "1"}, {"M": {}}, {"S": "x"}]}}}),
        ),
        ("/ConsumedCapacity/CapacityUnits", json!(0.5)),
        ("/ConsumedCapacity/Table/CapacityUnits", json!(1.0)),
    ];
    for (pointer, value) in expected {
        assert_eq!(at(&decoded, pointer)?, &value, "{pointer}");
    }
    Ok(())
}

#[test]
fn union_errors_follow_the_reference() -> TestResult<()> {
    let services = services()?;
    let dynamodb = services.get("dynamodb")?;
    let cases = [
        (r#"{"Item":{"a":{}}}"#, "expected a union variant"),
        (r#"{"Item":{"a":{"S":null}}}"#, "expected a union variant"),
        (
            r#"{"Item":{"a":{"S":"x","N":"1"}}}"#,
            "invalid input: encountered mixed variants in union",
        ),
        (
            r#"{"Item":{"a":{"S":"x","Future":1}}}"#,
            "invalid input: encountered mixed variants in union",
        ),
        (r#"{"Item":{"a":[]}}"#, "type mismatch: expected object"),
        (r#"{"Item":{"a":null}}"#, "type mismatch: expected object"),
        (r#"{"Item":{"a":{"SS":["x",null]}}}"#, "type mismatch: expected string"),
        (r#"{"Item":{"a":{"B":"!!!"}}}"#, "invalid input: invalid base64: "),
        (r#"{"Item":{"a":{"BOOL":"true"}}}"#, "type mismatch: expected boolean"),
    ];
    for (body, expected) in cases {
        let error = root_error(dynamodb, "GetItem", body)?;
        assert!(error.starts_with(expected), "{body}: {error}");
    }
    let unknown = root_with(
        dynamodb,
        "GetItem",
        MemberExclusions::default(),
        r#"{"Item":{"a":{"Future":{"x":[1]}}}}"#,
    )?;
    assert!(
        matches!(&unknown, Err(DecodeError::UnknownUnion(name)) if name.ends_with("AttributeValue")),
        "{unknown:?}"
    );
    let field = member(dynamodb, "AttributeValue", "S")?.field;
    let excluded = root_with(
        dynamodb,
        "GetItem",
        MemberExclusions::new([field])?,
        r#"{"Item":{"a":{"S":"x"},"b":{"N":"1"}}}"#,
    )??;
    assert_eq!(at(&excluded, "/Item")?, &json!({"a": {}, "b": {"N": "1"}}));
    Ok(())
}

#[test]
fn bedrock_agent_get_prompt_decodes_documents_and_unions() -> TestResult<()> {
    let services = services()?;
    let bedrock = services.get("bedrock-agent")?;
    let body = r#"{"name":"p","id":"ID","arn":"arn","version":"DRAFT",
"createdAt":"2024-05-01T10:00:00.25Z","updatedAt":"2024-05-01T12:00:00+02:00",
"variants":[{"name":"v","templateType":"TEXT",
"templateConfiguration":{"text":{"text":"hello"}},
"inferenceConfiguration":{"text":{"temperature":0.1,"topP":1,"maxTokens":256,"stopSequences":["x"]}},
"additionalModelRequestFields":{"k":[1,-2,1.5,true,null,"s",{"n":{}}],"big":18446744073709551616}},
{"name":"w","templateType":"TEXT","templateConfiguration":{"text":{"text":"t"}},
"additionalModelRequestFields":"scalar"}]}"#;
    let decoded = root(bedrock, "GetPrompt", body)?;
    let tenth = f64::from(0.1_f32);
    let expected = [
        ("/createdAt", json!("1714557600:250000000")),
        ("/updatedAt", json!("1714557600:0")),
        ("/variants/0/templateConfiguration/text/text", json!("hello")),
        ("/variants/0/inferenceConfiguration/text/temperature", json!(tenth)),
        ("/variants/0/inferenceConfiguration/text/topP", json!(1.0)),
        ("/variants/0/inferenceConfiguration/text/maxTokens", json!(256)),
        (
            "/variants/0/additionalModelRequestFields",
            json!({"k": [1, -2, 1.5, true, null, "s", {"n": {}}], "big": 18_446_744_073_709_551_616.0_f64}),
        ),
        ("/variants/1/additionalModelRequestFields", json!("scalar")),
    ];
    for (pointer, value) in expected {
        assert_eq!(at(&decoded, pointer)?, &value, "{pointer}");
    }
    let null = root(
        bedrock,
        "GetPrompt",
        r#"{"variants":[{"name":"v","additionalModelRequestFields":null}]}"#,
    )?;
    assert!(null.pointer("/variants/0/additionalModelRequestFields").is_none());
    let large = root_with(
        bedrock,
        "GetPrompt",
        MemberExclusions::default(),
        r#"{"variants":[{"additionalModelRequestFields":[9223372036854775808]}]}"#,
    )?;
    assert!(matches!(large, Err(DecodeError::DocumentInteger)), "{large:?}");
    Ok(())
}

#[test]
fn sparse_collections_keep_nulls_and_dense_collections_reject_them() -> TestResult<()> {
    let services = services()?;
    let cases = services.get("connectcases")?;
    let body = r#"{"auditEvents":[null,{"eventId":"e","type":"Case.Created",
"performedTime":"2024-05-01T10:00:00Z","fields":[null,{"eventFieldId":"f",
"oldValue":{"emptyValue":{}},"newValue":{"doubleValue":"NaN"}},
{"eventFieldId":"g","newValue":{"doubleValue":2}},
{"eventFieldId":"h","newValue":{"booleanValue":true}}]}]}"#;
    let decoded = root(cases, "GetCaseAuditEvents", body)?;
    let expected = [
        ("/auditEvents/0", Json::Null),
        ("/auditEvents/1/performedTime", json!("1714557600:0")),
        ("/auditEvents/1/fields/0", Json::Null),
        ("/auditEvents/1/fields/1/oldValue", json!({"emptyValue": {}})),
        ("/auditEvents/1/fields/1/newValue", json!({"doubleValue": "NaN"})),
        ("/auditEvents/1/fields/2/newValue", json!({"doubleValue": 2.0})),
        ("/auditEvents/1/fields/3/newValue", json!({"booleanValue": true})),
    ];
    for (pointer, value) in expected {
        assert_eq!(at(&decoded, pointer)?, &value, "{pointer}");
    }
    assert_eq!(
        root(cases, "ListTagsForResource", r#"{"tags":{"a":null,"b":"c"}}"#)?,
        json!({"tags": {"a": null, "b": "c"}})
    );
    let lambda = services.get("lambda")?;
    assert_eq!(
        root_error(lambda, "ListTags", r#"{"Tags":{"a":null}}"#)?,
        "type mismatch: expected string"
    );
    assert_eq!(
        root_error(lambda, "ListFunctions", r#"{"Functions":[null]}"#)?,
        "type mismatch: expected object"
    );
    Ok(())
}

#[test]
fn excluded_members_are_skipped_at_root_and_nested() -> TestResult<()> {
    let services = services()?;
    let dynamodb = services.get("dynamodb")?;
    let token = member(dynamodb, "ListTablesOutput", "LastEvaluatedTableName")?.field;
    let decoded = root_with(
        dynamodb,
        "ListTables",
        MemberExclusions::new([token])?,
        r#"{"TableNames":["a"],"LastEvaluatedTableName":{"wrong":["type"]}}"#,
    )??;
    assert_eq!(decoded, json!({"TableNames": ["a"]}));
    let arn = member(dynamodb, "TableDescription", "TableArn")?.field;
    let schema = member(dynamodb, "TableDescription", "KeySchema")?.field;
    let decoded = root_with(
        dynamodb,
        "DescribeTable",
        MemberExclusions::new([arn, schema])?,
        DESCRIBE_TABLE,
    )??;
    assert!(decoded.pointer("/Table/TableArn").is_none());
    assert!(decoded.pointer("/Table/KeySchema").is_none());
    assert_eq!(at(&decoded, "/Table/TableName")?, &json!("orders"));
    Ok(())
}

fn nested_list(levels: usize) -> String {
    let mut body = String::from(r#"{"Item":{"a":"#);
    for _ in 0..levels {
        body.push_str(r#"{"L":["#);
    }
    body.push_str(r#"{"S":"x"}"#);
    for _ in 0..levels {
        body.push_str("]}");
    }
    body.push_str("}}");
    body
}

fn nested_arrays(prefix: &str, levels: usize, suffix: &str) -> String {
    format!("{prefix}{}{}{suffix}", "[".repeat(levels), "]".repeat(levels))
}

#[test]
fn nesting_beyond_the_limits_is_rejected() -> TestResult<()> {
    let services = services()?;
    let dynamodb = services.get("dynamodb")?;
    let shallow = root(dynamodb, "GetItem", &nested_list(8))?;
    assert!(shallow.pointer("/Item/a/L/0/L/0/L/0").is_some());
    let deep = root_with(dynamodb, "GetItem", MemberExclusions::default(), &nested_list(40))?;
    assert!(matches!(deep, Err(DecodeError::Depth)), "{deep:?}");
    let bedrock = services.get("bedrock-agent")?;
    let prefix = r#"{"variants":[{"additionalModelRequestFields":"#;
    let document = nested_arrays(prefix, 8, "}]}");
    assert!(root(bedrock, "GetPrompt", &document).is_ok());
    let document = nested_arrays(prefix, 40, "}]}");
    let deep = root_with(bedrock, "GetPrompt", MemberExclusions::default(), &document)?;
    assert!(matches!(deep, Err(DecodeError::DocumentDepth)), "{deep:?}");
    let unknown = nested_arrays(r#"{"Future":"#, 127, "}");
    assert_eq!(root(dynamodb, "ListTables", &unknown)?, json!({}));
    let unknown = nested_arrays(r#"{"Future":"#, 128, "}");
    assert_eq!(
        root_error(dynamodb, "ListTables", &unknown)?,
        "maximum nesting depth exceeded"
    );
    Ok(())
}

#[test]
fn scalar_values_and_error_texts_follow_the_reference() -> TestResult<()> {
    let services = services()?;
    let cases: [(&str, &str, &str, &str, Result<Json, &str>); 30] = [
        ("ecs", "Cluster", "runningTasksCount", "2147483647", Ok(json!(2_147_483_647))),
        ("ecs", "Cluster", "runningTasksCount", "-2147483648", Ok(json!(-2_147_483_648_i64))),
        ("ecs", "Cluster", "runningTasksCount", "2147483648", Err("invalid input: value out of range for integer")),
        ("ecs", "Cluster", "runningTasksCount", "1.0", Err("type mismatch: expected integer, found floating-point number")),
        ("ecs", "Cluster", "runningTasksCount", "1e2", Err("type mismatch: expected integer, found floating-point number")),
        ("ecs", "Cluster", "runningTasksCount", "\"1\"", Err("type mismatch: expected integer")),
        ("ecs", "Cluster", "runningTasksCount", "null", Err("type mismatch: expected integer")),
        ("dynamodb", "TableDescription", "ItemCount", "9223372036854775807", Ok(json!(i64::MAX))),
        ("dynamodb", "TableDescription", "ItemCount", "-9223372036854775808", Ok(json!(i64::MIN))),
        ("dynamodb", "TableDescription", "ItemCount", "9223372036854775808", Err("invalid input: number too large to fit in target type")),
        ("dynamodb", "TableDescription", "ItemCount", "18446744073709551616", Err("type mismatch: expected integer, found floating-point number")),
        ("dynamodb", "TableDescription", "TableName", "\"a\\u00e9\\ud83d\\ude00\\/\"", Ok(json!("aé😀/"))),
        ("dynamodb", "TableDescription", "TableName", "5", Err("type mismatch: expected string")),
        ("dynamodb", "TableDescription", "TableName", "\"\\ud83d\"", Err("invalid input: ")),
        ("dynamodb", "TableDescription", "TableStatus", "\"FUTURE\"", Ok(json!("FUTURE"))),
        ("dynamodb", "TableDescription", "TableStatus", "true", Err("type mismatch: expected string")),
        ("dynamodb", "TableDescription", "DeletionProtectionEnabled", "true", Ok(json!(true))),
        ("dynamodb", "TableDescription", "DeletionProtectionEnabled", "0", Err("type mismatch: expected boolean")),
        ("dynamodb", "ConsumedCapacity", "CapacityUnits", "1e400", Ok(json!("inf"))),
        ("dynamodb", "ConsumedCapacity", "CapacityUnits", "\"-Infinity\"", Ok(json!("-inf"))),
        ("dynamodb", "ConsumedCapacity", "CapacityUnits", "\"1.5\"", Err("type mismatch: only `Infinity`, `-Infinity`, `NaN` can represent a float as a string but found `1.5`")),
        ("dynamodb", "ConsumedCapacity", "CapacityUnits", "\"abc\"", Err("invalid input: invalid float literal")),
        ("dynamodb", "ConsumedCapacity", "CapacityUnits", "true", Err("type mismatch: expected number")),
        ("dynamodb", "TableDescription", "CreationDateTime", "-1", Ok(json!("-1:0"))),
        ("dynamodb", "TableDescription", "CreationDateTime", "\"2024-05-01T10:00:00Z\"", Ok(json!("1714557600:0"))),
        ("dynamodb", "TableDescription", "CreationDateTime", "18446744073709551615", Err("invalid input: epoch-seconds value 18446744073709551615 overflows i64; cannot construct DateTime")),
        ("dynamodb", "TableDescription", "CreationDateTime", "\"yesterday\"", Err("invalid timestamp string: ")),
        ("dynamodb", "TableDescription", "CreationDateTime", "true", Err("type mismatch: expected timestamp")),
        ("mediaconvert", "Queue", "CreatedAt", "\"2024-05-01T10:00:00Z\"", Err("invalid timestamp string: ")),
        ("dynamodb", "TableDescription", "KeySchema", "{}", Err("type mismatch: expected array")),
    ];
    for (service, owner, name, body, expected) in cases {
        let decoded = payload(services.get(service)?, owner, name, body)?;
        match (decoded, expected) {
            (Ok(Some(value)), Ok(expected)) => assert_eq!(value, expected, "{owner}.{name} {body}"),
            (Err(error), Err(expected)) => {
                let text = error.to_string();
                assert!(text.starts_with(expected), "{owner}.{name} {body}: {text}");
            }
            (decoded, expected) => {
                return Err(format!("{owner}.{name} {body}: {decoded:?} vs {expected:?}").into());
            }
        }
    }
    Ok(())
}

#[test]
fn single_precision_members_round_through_f32() -> TestResult<()> {
    let services = services()?;
    let bedrock = services.get("bedrock-agent")?;
    let owner = "PromptModelInferenceConfiguration";
    let narrowed = payload(bedrock, owner, "temperature", "0.3")??;
    assert_eq!(narrowed, Some(json!(f64::from(0.3_f32))));
    let overflow = payload(bedrock, owner, "temperature", "1e39")??;
    assert_eq!(overflow, Some(json!("inf")));
    let named = payload(bedrock, owner, "temperature", "\"NaN\"")??;
    assert_eq!(named, Some(json!("NaN")));
    Ok(())
}

#[test]
fn payload_decodes_structures_unions_and_documents() -> TestResult<()> {
    let services = services()?;
    let dynamodb = services.get("dynamodb")?;
    assert_eq!(payload(dynamodb, "DescribeTableOutput", "Table", "")??, None);
    assert_eq!(payload(dynamodb, "DescribeTableOutput", "Table", " \n")??, None);
    let table = payload(dynamodb, "DescribeTableOutput", "Table", r#"{"TableName":"t","ItemCount":1}"#)??
        .ok_or("payload absent")?;
    assert_eq!(at(&table, "/TableName")?, &json!("t"));
    assert_eq!(at(&table, "/ItemCount")?, &json!(1));
    let ecs = services.get("ecs")?;
    let cluster = payload(ecs, "Clusters", "member", "{}");
    assert!(cluster.is_err());
    let filled = decode_payload_value(ecs, "{}")?;
    assert_eq!(at(&filled, "/runningTasksCount")?, &json!(0));
    let item = payload(dynamodb, "AttributeValue", "M", r#"{"k":{"NULL":true}}"#)??;
    assert_eq!(item, Some(json!({"k": {"NULL": true}})));
    let bedrock = services.get("bedrock-agent")?;
    let document = payload(bedrock, "PromptVariant", "additionalModelRequestFields", "null")??;
    assert_eq!(document, Some(Json::Null));
    let document = payload(bedrock, "PromptVariant", "additionalModelRequestFields", "[1,{\"a\":2.5}]")??;
    assert_eq!(document, Some(json!([1, {"a": 2.5}])));
    Ok(())
}

fn decode_payload_value(ecs: &ServiceIr, body: &str) -> TestResult<Json> {
    let clusters = shape(ecs, "DescribeClustersResponse")?;
    let (_, list) = clusters.member_by_name("clusters").ok_or("clusters absent")?;
    let ShapeKind::List(list) = &ecs.shape(list.target)?.kind else {
        return Err("clusters is not a list".into());
    };
    let cluster = ecs.shape(list.element.target)?;
    let context = DecodeContext::new(ecs, MemberExclusions::default());
    let mut decoder = super::Decoder::new(&context, body.as_bytes(), 0);
    let first = decoder.next()?;
    let value = decoder.value(cluster, None, &first, 0)?;
    decoder.finish()?;
    render(ecs, Some(cluster), &value)
}

#[test]
fn malformed_bodies_report_reference_texts() -> TestResult<()> {
    let services = services()?;
    let dynamodb = services.get("dynamodb")?;
    let cases = [
        ("[]", "type mismatch: expected object"),
        ("5", "type mismatch: expected object"),
        ("null", "type mismatch: expected object"),
        ("{} {}", "invalid input: unexpected trailing characters after the JSON value"),
        ("{}]", "Error at offset 2: unexpected token ']'"),
        (r#"{"TableNames":"#, "invalid input: unexpected end of input"),
        (r#"{"TableNames":["a""#, "Error at offset 18: unexpected end of stream"),
        (r#"{"TableNames":{"a":1}}"#, "type mismatch: expected array"),
        (r#"{"TableNames":[1]}"#, "type mismatch: expected string"),
        (r#"{"TableNames":[nul]}"#, "Error at offset 15: expected literal: null"),
    ];
    for (body, expected) in cases {
        assert_eq!(root_error(dynamodb, "ListTables", body)?, expected, "{body}");
    }
    Ok(())
}
