use super::*;

fn indices() -> [Parent; 2] {
    [
        "11111111-1111-1111-1111-111111111111",
        "22222222-2222-2222-2222-222222222222",
    ]
    .map(|id| Parent {
        binding: id.to_owned(),
        id: id.to_owned(),
        kind: "AWS::Kendra::Index",
        row: json!({"Id":id,"Name":"index metadata","Status":"ACTIVE"}),
    })
}

fn kendra(operation: &'static str, items: &'static str, kind: &'static str) -> Case {
    Case {
        service: "kendra",
        date: "2019-02-03",
        root: "ListIndices",
        root_items: "IndexConfigurationSummaryItems",
        operation,
        items,
        input: "IndexId",
        token: "NextToken",
        kind,
        relation: "IN_INDEX",
        forbidden: &[
            "DescribeDataSource",
            "DescribeFaq",
            "DescribeExperience",
            "DescribeQuerySuggestionsBlockList",
            "DescribeThesaurus",
            "DescribeFeaturedResultsSet",
            "DescribeAccessControlConfiguration",
            "Query",
            "Retrieve",
            "GetQuerySuggestions",
        ],
    }
}

#[tokio::test]
async fn given_two_indexes_when_data_source_pages_resume_then_duplicate_ids_are_index_qualified_without_connector_detail()
-> TestResult {
    exercise(
        kendra("ListDataSources", "SummaryItems", "AWS::Kendra::DataSource"),
        indices(),
    )
    .await
}

#[tokio::test]
async fn given_two_indexes_when_faq_pages_resume_then_duplicate_ids_are_index_qualified_without_faq_content()
-> TestResult {
    exercise(
        kendra("ListFaqs", "FaqSummaryItems", "AWS::Kendra::Faq"),
        indices(),
    )
    .await
}

#[tokio::test]
async fn given_two_indexes_when_experience_pages_resume_then_home_endpoint_metadata_and_index_edges_survive_without_search()
-> TestResult {
    exercise(
        kendra(
            "ListExperiences",
            "SummaryItems",
            "AWS::ApiOnly::KendraExperience",
        ),
        indices(),
    )
    .await
}

#[tokio::test]
async fn given_two_indexes_when_blocklist_pages_resume_then_duplicate_ids_are_index_qualified_without_blocked_phrases()
-> TestResult {
    exercise(
        kendra(
            "ListQuerySuggestionsBlockLists",
            "BlockListSummaryItems",
            "AWS::Kendra::QuerySuggestionsBlockList",
        ),
        indices(),
    )
    .await
}

#[tokio::test]
async fn given_two_indexes_when_thesaurus_pages_resume_then_duplicate_ids_are_index_qualified_without_thesaurus_content()
-> TestResult {
    exercise(
        kendra(
            "ListThesauri",
            "ThesaurusSummaryItems",
            "AWS::Kendra::Thesaurus",
        ),
        indices(),
    )
    .await
}

#[tokio::test]
async fn given_two_indexes_when_featured_result_explicit_tokens_resume_then_parent_qualified_ids_survive_without_query_documents()
-> TestResult {
    exercise(
        kendra(
            "ListFeaturedResultsSets",
            "FeaturedResultsSetSummaryItems",
            "AWS::Kendra::FeaturedResultsSet",
        ),
        indices(),
    )
    .await
}

#[tokio::test]
async fn given_two_indexes_when_acl_identifier_pages_resume_then_configurations_remain_index_qualified_without_document_acls()
-> TestResult {
    exercise(
        kendra(
            "ListAccessControlConfigurations",
            "AccessControlConfigurations",
            "AWS::ApiOnly::KendraAccessControlConfiguration",
        ),
        indices(),
    )
    .await
}

#[tokio::test]
async fn given_two_keyspaces_when_scalar_type_pages_resume_then_duplicate_names_remain_qualified_without_type_or_table_reads()
-> TestResult {
    let parents = ["keyspace_a", "keyspace_b"].map(|name| {
        let arn = format!("arn:aws:cassandra:us-east-1:123456789012:/keyspace/{name}/");
        Parent {
            binding: name.to_owned(),
            id: arn.clone(),
            kind: "AWS::Cassandra::Keyspace",
            row: json!({"keyspaceName":name,"resourceArn":arn}),
        }
    });
    exercise(
        Case {
            service: "keyspaces",
            date: "2022-02-10",
            root: "ListKeyspaces",
            root_items: "keyspaces",
            operation: "ListTypes",
            items: "types",
            input: "keyspaceName",
            token: "nextToken",
            kind: "AWS::Cassandra::Type",
            relation: "IN_KEYSPACE",
            forbidden: &["GetType"],
        },
        parents,
    )
    .await
}

#[test]
fn given_reserved_and_user_keyspaces_when_discovered_then_only_user_tables_and_types_are_queued()
-> TestResult {
    let service = "keyspaces";
    let operations = ["ListKeyspaces", "ListTables", "GetTable", "ListTypes"];
    let compiled = compile(service, "2022-02-10", &operations)?;
    let catalog = RuntimeCatalog::from_bytes(&compiled.bytes)?;
    let root = catalog.lookup(service, "ListKeyspaces").ok_or("no root")?;
    let account = AccountId::parse("123456789012")?;
    let home = RegionId::parse("us-east-1")?;
    let region = Region::Regional(home.clone());
    let scope = ScopeKey::new(
        account.clone(),
        region.clone(),
        ServiceId::parse(service)?,
        OperationId::parse("ListKeyspaces")?,
        None,
    )?;
    let sweep = SweepId::new("owned-keyspaces".into())?;
    let consumers = ConsumerIndex::build(&catalog)?;
    let context = Context::new(root, &sweep, &account, &home, &consumers);
    let request = input::root_bindings(root, Some(&account), Some(&region))?;
    let keyspaces = [
        "system",
        "system_schema",
        "system_schema_mcs",
        "system_multiregion_info",
        "system_backup",
    ]
    .map(|name| {
        json!({
            "keyspaceName":name,
            "resourceArn":format!("arn:aws:cassandra:us-east-1:123456789012:/keyspace/{name}/")
        })
    });
    let response = crate::sdk_test_support::record_from_json(
        &compiled.fields,
        &json!({"keyspaces":keyspaces}),
    )?;
    let (observations, children) = project_children(
        &catalog,
        &context,
        &scope,
        &request,
        &response,
        &DiscoveryContext::decode(&[])?,
    )?;
    assert_eq!(observations.len(), 1);
    assert_eq!(children.len(), 2);
    let mut names = BTreeSet::new();
    for child in children {
        let operation = child.scope().operation().as_str();
        names.insert(operation.to_owned());
        let bindings = Record::from_bytes(child.bindings().to_vec())?;
        let id = compiled
            .fields
            .id("keyspaceName")
            .ok_or("no keyspace field")?;
        let value = bindings
            .root()
            .get_field(id)?
            .ok_or("no keyspace binding")?;
        assert!(matches!(value, ValueRef::Text("system_backup")));
    }
    assert_eq!(
        names,
        BTreeSet::from(["ListTables".to_owned(), "ListTypes".to_owned()])
    );
    Ok(())
}
