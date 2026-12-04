//! Operation lookup from requests, using the real models.

use synth::{Model, SynthParams, respond};

fn load(dir: &str) -> Model {
    let models =
        std::env::var("FASTPATH_MODELS").expect("FASTPATH_MODELS must name the models directory");
    Model::load_service(models, dir).unwrap_or_else(|e| panic!("loading {dir}: {e}"))
}

#[test]
fn x_amz_target_names_the_operation() {
    let ddb = load("dynamodb");
    let op = ddb
        .operation_for_request("POST", "/", Some("DynamoDB_20120810.ListTables"), None)
        .unwrap();
    assert_eq!(op.name, "ListTables");
    assert_eq!(op.id, "com.amazonaws.dynamodb#ListTables");
    // A different service prefix does not name an operation of this service.
    assert!(
        ddb.operation_for_request("POST", "/", Some("OtherService.ListTables"), None)
            .is_err()
    );
    assert!(
        ddb.operation_for_request("POST", "/", Some("DynamoDB_20120810.NoSuchOp"), None)
            .is_err()
    );
}

#[test]
fn action_form_names_the_operation() {
    let iam = load("iam");
    let op = iam
        .operation_for_request("POST", "/", None, Some("ListRoles"))
        .unwrap();
    assert_eq!(op.name, "ListRoles");
    assert!(
        iam.operation_for_request("POST", "/", None, Some("Nope"))
            .is_err()
    );
}

#[test]
fn rest_path_and_query_name_the_operation() {
    let r53 = load("route-53");
    let op = r53
        .operation_for_request("GET", "/2013-04-01/hostedzone", None, None)
        .unwrap();
    assert_eq!(op.name, "ListHostedZones");

    let s3 = load("s3");
    let list = s3
        .operation_for_request("GET", "/?x-id=ListBuckets", None, None)
        .unwrap();
    assert_eq!(list.name, "ListBuckets");
    // A label segment matches a bucket name; the literal `acl` query pair selects GetBucketAcl.
    let acl = s3
        .operation_for_request("GET", "/my-bucket?acl", None, None)
        .unwrap();
    assert_eq!(acl.name, "GetBucketAcl");
    let objects = s3
        .operation_for_request("GET", "/my-bucket", None, None)
        .unwrap();
    assert_eq!(objects.name, "ListObjects");
    assert!(
        r53.operation_for_request("DELETE", "/2013-04-01/hostedzone", None, None)
            .is_err()
    );
}

#[test]
fn request_names_round_trip_through_respond() {
    let ddb = load("dynamodb");
    let op = ddb
        .operation_for_request("POST", "/", Some("DynamoDB_20120810.ListTables"), None)
        .unwrap();
    let p = SynthParams {
        items: 2,
        page: 0,
        pages: 1,
        seed: 11,
        items_path_override: None,
    };
    let resp = respond(&ddb, &op.name, &p).unwrap();
    assert_eq!(resp.status, 200);
    assert!(
        resp.headers
            .iter()
            .any(|(k, v)| k == "Content-Type" && v == "application/x-amz-json-1.0")
    );
}
