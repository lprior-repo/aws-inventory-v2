//! Golden bodies written by hand in the shape real AWS responses take. The oracle must read
//! them back to the rows and token the documents contain.

use synth::{Expected, Model, Response, expected_rows, expected_token};

fn load(dir: &str) -> Model {
    let models =
        std::env::var("FASTPATH_MODELS").expect("FASTPATH_MODELS must name the models directory");
    Model::load_service(models, dir).unwrap_or_else(|e| panic!("loading {dir}: {e}"))
}

fn response(body: &str) -> Response {
    Response {
        status: 200,
        headers: Vec::new(),
        body: body.as_bytes().to_vec(),
        next_token: None,
    }
}

fn column<'a>(row: &'a [(String, Expected)], name: &str) -> &'a Expected {
    &row.iter()
        .find(|(c, _)| c == name)
        .unwrap_or_else(|| panic!("no column {name}"))
        .1
}

#[test]
fn ec2_describe_instances_golden() {
    let model = load("ec2");
    let resp = response(include_str!("golden/ec2_describe_instances.xml"));
    let rows = expected_rows(&model, "DescribeInstances", &resp, None).unwrap();
    assert_eq!(rows.len(), 2);
    assert_eq!(
        column(&rows[0], "reservation_id"),
        &Expected::Text("r-0123456789abcdef0".into())
    );
    assert_eq!(
        column(&rows[0], "owner_id"),
        &Expected::Text("123456789012".into())
    );
    assert_eq!(
        column(&rows[0], "groups"),
        &Expected::Json(serde_json::json!([]))
    );
    // Nested structures keep the model's member names.
    let Expected::Json(serde_json::Value::Array(instances)) = column(&rows[0], "instances") else {
        panic!("instances is not an array");
    };
    assert_eq!(instances.len(), 1);
    assert_eq!(instances[0]["InstanceId"], "i-0a1b2c3d4e5f60718");
    assert_eq!(instances[0]["InstanceType"], "t3.micro");
    assert_eq!(instances[0]["State"]["Name"], "running");
    assert_eq!(
        column(&rows[1], "instances"),
        &Expected::Json(serde_json::json!([]))
    );
    assert_eq!(
        expected_token(&model, "DescribeInstances", &resp)
            .unwrap()
            .as_deref(),
        Some("AQAAAAAAAE7k2bKq")
    );
}

#[test]
fn iam_list_roles_golden() {
    let model = load("iam");
    let resp = response(include_str!("golden/iam_list_roles.xml"));
    let rows = expected_rows(&model, "ListRoles", &resp, None).unwrap();
    assert_eq!(rows.len(), 2);
    assert_eq!(
        column(&rows[0], "role_name"),
        &Expected::Text("lambda-exec".into())
    );
    assert_eq!(
        column(&rows[0], "path"),
        &Expected::Text("/service-role/".into())
    );
    assert_eq!(
        column(&rows[0], "create_date"),
        &Expected::TimestampMicrosUnix(1_336_579_870_000_000)
    );
    // IAM writes timestamps without a fraction on some items and with one on others.
    assert_eq!(
        column(&rows[1], "create_date"),
        &Expected::TimestampMicrosUnix(1_709_622_489_123_000)
    );
    assert_eq!(column(&rows[1], "role_last_used"), &Expected::Null);
    assert_eq!(
        expected_token(&model, "ListRoles", &resp)
            .unwrap()
            .as_deref(),
        Some("PAGINATION-TOKEN-2")
    );
}

#[test]
fn dynamodb_list_tables_golden() {
    let model = load("dynamodb");
    let resp = response(include_str!("golden/dynamodb_list_tables.json"));
    let rows = expected_rows(&model, "ListTables", &resp, None).unwrap();
    let names: Vec<&Expected> = rows.iter().map(|r| column(r, "value")).collect();
    assert_eq!(
        names,
        vec![
            &Expected::Text("Orders".into()),
            &Expected::Text("Customers".into()),
            &Expected::Text("Audit-2024".into()),
        ]
    );
    assert_eq!(
        expected_token(&model, "ListTables", &resp)
            .unwrap()
            .as_deref(),
        Some("Audit-2024")
    );
}
