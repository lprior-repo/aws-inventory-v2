use super::*;

struct Producer {
    root: &'static str,
    operation: &'static str,
    input: &'static str,
}

#[derive(Clone, Copy, Debug)]
enum Duplicate {
    Equal,
    Absent,
    Foreign,
    Null,
    WrongType,
}

fn rows() -> (
    Json,
    Json,
    &'static str,
    &'static str,
    &'static str,
    &'static str,
) {
    (
        json!({"IdentityStoreId":"d-1111111111","IdentityStoreArn":"arn:aws:identitystore::123456789012:identitystore/d-1111111111"}),
        json!({"GroupArn":"arn:aws:identitystore::123456789012:group/group-a","GroupId":"group-a","IdentityStoreId":"d-1111111111"}),
        "IdentityStores",
        "Groups",
        "IdentityStoreId",
        "d-1111111111",
    )
}

async fn exercise_assertion(service: &str, date: &str, producer: Producer) -> TestResult {
    let compiled = compile(service, date, &[producer.root, producer.operation])?;
    let catalog = RuntimeCatalog::from_bytes(&compiled.bytes)?;
    let root = catalog
        .lookup(service, producer.root)
        .ok_or("root plan absent")?;
    let child = catalog
        .lookup(service, producer.operation)
        .ok_or("child plan absent")?;
    for duplicate in [
        Duplicate::Equal,
        Duplicate::Absent,
        Duplicate::Foreign,
        Duplicate::Null,
        Duplicate::WrongType,
    ] {
        let scenario = Scenario::new(&catalog).await?;
        let (parent, mut row, root_items, items, selected, owner) = rows();
        scenario.seed(root).await?;
        let lease = scenario
            .store
            .claim(&scenario.sweep, 1000, 10000)
            .await?
            .ok_or("root lease absent")?;
        let (request, _) = scenario.request(root, &lease).await?;
        scenario
            .apply(
                &catalog,
                root,
                lease,
                &request,
                json!({(root_items):[parent]}),
                1,
            )
            .await?;
        let next_lease = scenario
            .store
            .claim(&scenario.sweep, 1000, 10000)
            .await?
            .ok_or("bound child absent")?;
        assert_eq!(next_lease.scope().operation().as_str(), producer.operation);
        let (resolved_request, wire) = scenario.request(child, &next_lease).await?;
        let field = compiled
            .fields
            .id(producer.input)
            .ok_or("input field absent")?;
        assert_eq!(
            record::path_value(resolved_request.root(), &[field])?
                .map(|value| value.to_value())
                .transpose()?,
            Some(Value::Text(owner.to_owned()))
        );
        assert!(
            wire.contains(owner),
            "native child wire omitted bound owner: {wire}"
        );
        let first = row.clone();
        let object = row.as_object_mut().ok_or("summary is not an object")?;
        object.insert(
            "GroupArn".to_owned(),
            json!("arn:aws:identitystore::123456789012:group/group-b"),
        );
        object.insert("GroupId".to_owned(), json!("group-b"));
        match duplicate {
            Duplicate::Equal => {}
            Duplicate::Absent => {
                object.remove(selected);
            }
            Duplicate::Foreign => {
                object.insert(selected.to_owned(), json!("foreign-parent"));
            }
            Duplicate::Null => {
                object.insert(selected.to_owned(), Json::Null);
            }
            Duplicate::WrongType => {
                object.insert(selected.to_owned(), json!(7));
            }
        }
        let result = scenario
            .apply(
                &catalog,
                child,
                next_lease,
                &resolved_request,
                json!({(items):[first,row]}),
                0,
            )
            .await;
        let accepted = matches!(duplicate, Duplicate::Equal | Duplicate::Absent);
        if accepted {
            result?;
        } else {
            assert!(
                result.is_err(),
                "{service}.{} accepted {duplicate:?}",
                producer.operation
            );
        }
        let reader = scenario.reader().await?;
        let count: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM inventory.resource_facets WHERE kind=$1")
                .bind(child.kind().as_str())
                .fetch_one(&reader)
                .await?;
        assert_eq!(
            count,
            if accepted { 2 } else { 0 },
            "{service}.{} {duplicate:?}",
            producer.operation
        );
        let edges: Vec<(String,)> =
            sqlx::query_as("SELECT to_id FROM inventory.edges WHERE from_kind=$1 ORDER BY from_id")
                .bind(child.kind().as_str())
                .fetch_all(&reader)
                .await?;
        assert_eq!(edges.len(), if accepted { 2 } else { 0 });
        let parent_id = "arn:aws:identitystore::123456789012:identitystore/d-1111111111";
        assert!(edges.iter().all(|(id,)| id == parent_id));
        let parents: i64 =
            sqlx::query_scalar("SELECT COUNT(*) FROM inventory.resource_facets WHERE kind=$1")
                .bind(root.kind().as_str())
                .fetch_one(&reader)
                .await?;
        assert_eq!(
            parents, 1,
            "rejecting a child page must not erase its durable parent"
        );
        reader.close().await;
    }
    Ok(())
}

#[tokio::test]
async fn given_store_bound_groups_when_duplicate_store_is_equal_absent_or_hostile_then_native_pages_commit_atomically()
-> TestResult {
    exercise_assertion(
        "identitystore",
        "2020-06-15",
        Producer {
            root: "ListIdentityStores",
            operation: "ListGroups",
            input: "IdentityStoreId",
        },
    )
    .await
}
