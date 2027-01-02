use super::*;

fn row(account: &str, kind: &str, id: &str) -> Row {
    Row {
        account: account.to_owned(),
        region: "us-east-1".to_owned(),
        kind: kind.to_owned(),
        id: id.to_owned(),
        name: id.to_owned(),
        key: format!("{account}:{kind}:{id}"),
        record_bytes: Some(8),
        content_hash: Some("stored-hash".to_owned()),
        first_seen_ms: None,
        last_changed_ms: None,
        tags: Vec::new(),
        tags_truncated: false,
        tag_observation: None,
    }
}

#[test]
fn given_the_same_id_in_two_accounts_when_an_endpoint_is_looked_up_then_its_own_account_row_is_returned()
 {
    let mut data = Data::default();
    data.replace_page(
        vec![
            row("111111111111", "AWS::EC2::Vpc", "vpc-1"),
            row("222222222222", "AWS::EC2::Vpc", "vpc-1"),
        ],
        2,
        false,
    );
    let endpoint = inventory_read::model::GraphNode {
        account: "222222222222".to_owned(),
        region: "us-east-1".to_owned(),
        kind: "AWS::EC2::Vpc".to_owned(),
        id: "vpc-1".to_owned(),
    };
    let found = data.row_for_node(&endpoint).map(|row| row.account.clone());
    assert_eq!(found.as_deref(), Some("222222222222"));
}

#[test]
fn ontology_examples_can_open_outside_the_filtered_page_by_full_identity() {
    let hidden = row("111111111111", "AWS::IAM::Role", "provisioner");
    let visible = row("222222222222", "AWS::IAM::Role", "provisioner");
    let mut data = Data::default();
    data.replace_page(vec![visible], 1, false);
    data.set_estate(
        Estate {
            nodes: std::sync::Arc::new(vec![hidden.clone()]),
            ..Estate::default()
        },
        None,
    );
    let mut endpoint = inventory_read::model::GraphNode {
        account: hidden.account.clone(),
        region: hidden.region.clone(),
        kind: hidden.kind.clone(),
        id: hidden.id.clone(),
    };
    assert_eq!(data.row_for_node(&endpoint), Some(&hidden));
    endpoint.region = "eu-west-1".into();
    assert_eq!(data.row_for_node(&endpoint), None);
}

#[test]
fn page_replacement_selects_first_and_preserves_visible_selection() {
    let mut data = Data::default();
    data.replace_page(
        vec![
            row("111111111111", "AWS::EC2::VPC", "vpc-a"),
            row("111111111111", "AWS::EC2::Subnet", "subnet-a"),
        ],
        2,
        false,
    );
    assert_eq!(
        data.selected_row().map(|value| value.id.as_str()),
        Some("vpc-a")
    );
    assert!(data.select_visible(1));
    data.replace_page(
        vec![
            row("111111111111", "AWS::EC2::VPC", "vpc-a"),
            row("111111111111", "AWS::EC2::Subnet", "subnet-a"),
        ],
        2,
        false,
    );
    assert_eq!(
        data.selected_row().map(|value| value.id.as_str()),
        Some("subnet-a")
    );
}

#[test]
fn given_exact_match_on_a_later_page_then_it_replaces_the_first_page_fallback()
-> Result<(), &'static str> {
    let mut data = Data::default();
    data.set_filter(Filter {
        query: "prod".to_owned(),
        ..Filter::default()
    });
    data.replace_page(
        vec![row("111111111111", "AWS::EC2::Subnet", "subnet-prodish")],
        2,
        true,
    );
    let filter = data.begin_more().ok_or("more rows should be requested")?;
    assert!(data.apply_more(
        &filter,
        vec![row("111111111111", "AWS::EC2::Subnet", "prod")],
        false,
        None,
    ));
    assert_eq!(
        data.selected_row().map(|value| value.id.as_str()),
        Some("prod")
    );
    Ok(())
}

#[test]
fn given_operator_choice_when_exact_match_arrives_later_then_the_choice_is_kept()
-> Result<(), &'static str> {
    let mut data = Data::default();
    data.set_filter(Filter {
        query: "prod".to_owned(),
        ..Filter::default()
    });
    data.replace_page(
        vec![
            row("111111111111", "AWS::EC2::Subnet", "subnet-prodish"),
            row("111111111111", "AWS::EC2::Subnet", "subnet-other"),
        ],
        3,
        true,
    );
    let picked = row("111111111111", "AWS::EC2::Subnet", "subnet-other");
    assert!(data.select_row(picked));
    let filter = data.begin_more().ok_or("more rows should be requested")?;
    assert!(data.apply_more(
        &filter,
        vec![row("111111111111", "AWS::EC2::Subnet", "prod")],
        false,
        None,
    ));
    assert_eq!(
        data.selected_row().map(|value| value.id.as_str()),
        Some("subnet-other")
    );
    Ok(())
}

#[test]
fn search_page_selects_the_deployed_resource_over_an_api_only_record_with_the_same_id() {
    let mut data = Data::default();
    data.set_filter(Filter {
        query: " VPC-064 ".to_owned(),
        ..Filter::default()
    });
    let page = || {
        vec![
            row(
                "111111111111",
                "AWS::ApiOnly::Ec2ClassicLinkDnsSupport",
                "vpc-064",
            ),
            row(
                "111111111111",
                "AWS::ApiOnly::Ec2TagDescription",
                "vpc-064-tags",
            ),
            row("111111111111", "AWS::EC2::VPC", "vpc-064"),
        ]
    };
    data.replace_page(page(), 3, false);
    assert_eq!(
        data.selected_row().map(|value| value.kind.as_str()),
        Some("AWS::EC2::VPC")
    );

    assert!(data.select_visible(0));
    data.replace_page(page(), 3, false);
    assert_eq!(
        data.selected_row().map(|value| value.kind.as_str()),
        Some("AWS::ApiOnly::Ec2ClassicLinkDnsSupport")
    );

    data.set_filter(Filter {
        query: "vpc".to_owned(),
        ..Filter::default()
    });
    data.replace_page(page(), 3, false);
    assert_eq!(
        data.selected_row().map(|value| value.kind.as_str()),
        Some("AWS::ApiOnly::Ec2ClassicLinkDnsSupport")
    );
    data.set_filter(Filter {
        query: "vpc-064".to_owned(),
        ..Filter::default()
    });
    data.replace_page(page(), 3, false);
    assert_eq!(
        data.selected_row().map(|value| value.kind.as_str()),
        Some("AWS::EC2::VPC")
    );

    let mut partial = Data::default();
    partial.set_filter(Filter {
        query: "vpc-0".to_owned(),
        ..Filter::default()
    });
    partial.replace_page(page(), 3, false);
    assert_eq!(
        partial.selected_row().map(|value| value.kind.as_str()),
        Some("AWS::ApiOnly::Ec2ClassicLinkDnsSupport")
    );
}

#[test]
fn visual_node_count_includes_only_a_missing_selected_fallback() {
    let mut data = Data::default();
    assert_eq!(data.visual_node_count(), 0);

    let selected = row("111111111111", "AWS::EC2::VPC", "vpc-a");
    data.select_row(selected.clone());
    assert_eq!(data.visual_node_count(), 1);

    data.set_graph(
        Graph {
            nodes: vec![selected],
            ..Graph::default()
        },
        None,
    );
    assert_eq!(data.visual_node_count(), 1);

    data.set_graph(
        Graph {
            nodes: vec![row("111111111111", "AWS::EC2::VPC", "vpc-b")],
            ..Graph::default()
        },
        None,
    );
    assert_eq!(data.visual_node_count(), 2);
}

#[test]
fn page_replacement_drops_selection_that_disappears() {
    let mut data = Data::default();
    data.replace_page(
        vec![row("111111111111", "AWS::EC2::VPC", "vpc-a")],
        1,
        false,
    );
    assert_eq!(
        data.selected_row().map(|value| value.id.as_str()),
        Some("vpc-a")
    );
    data.replace_page(
        vec![row("222222222222", "AWS::EC2::VPC", "vpc-b")],
        1,
        false,
    );
    assert_eq!(
        data.selected_row().map(|value| value.account.as_str()),
        Some("222222222222")
    );
}

#[test]
fn filters_are_owned_and_query_state_is_normalized() {
    let mut data = Data::default();
    let account = String::from("111111111111");
    data.set_account(Some(&account));
    data.set_region(Some("us-east-1"));
    data.set_kind(Some("AWS::EC2::VPC"));
    data.set_query("  VPC-Alpha  ");
    assert_eq!(data.filter().account.as_deref(), Some("111111111111"));
    assert_eq!(data.filter().region.as_deref(), Some("us-east-1"));
    assert_eq!(data.filter().kind.as_deref(), Some("AWS::EC2::VPC"));
    assert_eq!(data.filter().query, "VPC-Alpha");
}

#[test]
fn empty_database_status_is_distinct_from_loading_and_error() {
    let mut data = Data::default();
    assert!(data.empty_inventory_unavailable());
    data.set_loading(true);
    assert_eq!(data.status_line(), "Loading inventory…");
    data.set_loading(false);
    data.set_counts(Counts::default());
    assert!(!data.empty_inventory_unavailable());
    assert_eq!(
        data.status_line(),
        "No deployed resources verified in this snapshot"
    );
    data.set_estate(
        Estate {
            unclassified: 4,
            unreadable: 2,
            ..Estate::default()
        },
        None,
    );
    assert_eq!(
        data.status_line(),
        "No deployed resources verified in this snapshot · 4 unknown · 2 unreadable"
    );
    data.set_estate(
        Estate {
            excluded: 3,
            ..Estate::default()
        },
        None,
    );
    assert_eq!(
        data.status_line(),
        "No deployed resources verified in this snapshot · 3 metadata records"
    );
    data.set_error(Some("schema version 13".to_owned()));
    assert!(data.status_line().contains("schema version 13"));
}

fn deployed_page(data: &mut Data, total: u64, loaded: usize) {
    data.set_counts(Counts {
        resources: 148,
        ..Counts::default()
    });
    let rows = (0..loaded)
        .map(|index| row("111111111111", "AWS::EC2::VPC", &format!("vpc-{index}")))
        .collect();
    data.replace_page(rows, total, false);
}

#[test]
fn given_inventory_read_error_when_an_estate_is_retained_then_status_marks_its_counts_as_stale() {
    let mut data = Data::default();
    deployed_page(&mut data, 148, 148);
    data.set_estate(
        Estate {
            nodes: std::sync::Arc::new(
                (0..148)
                    .map(|index| row("111111111111", "AWS::EC2::VPC", &format!("vpc-{index}")))
                    .collect(),
            ),
            excluded: 11_916,
            unclassified: 6,
            unreadable: 3,
            ..Estate::default()
        },
        None,
    );
    data.set_error(Some("connection lost".to_owned()));
    assert_eq!(
        data.status_line(),
        "Database error · connection lost · Last loaded snapshot: 148 map entries · 11,916 metadata records · 6 unknown · 3 unreadable"
    );
}

#[test]
fn given_excluded_records_when_inventory_opens_then_status_counts_only_deployed_resources() {
    let mut data = Data::default();
    deployed_page(&mut data, 148, 148);
    data.set_estate(
        Estate {
            nodes: std::sync::Arc::new(
                (0..148)
                    .map(|index| row("111111111111", "AWS::EC2::VPC", &format!("vpc-{index}")))
                    .collect(),
            ),
            excluded: 11_916,
            unclassified: 6,
            unreadable: 3,
            ..Estate::default()
        },
        None,
    );
    assert_eq!(
        data.status_line(),
        "148 deployed · 11,916 metadata records · 6 unknown · 3 unreadable"
    );
    deployed_page(&mut data, 148, 100);
    assert_eq!(
        data.status_line(),
        "148 deployed · 11,916 metadata records · 6 unknown · 3 unreadable · 100 shown"
    );
}

#[test]
fn given_filter_when_status_drawn_then_matches_are_out_of_all_deployed_resources() {
    let mut data = Data::default();
    data.set_filter(Filter {
        query: "vpc".to_owned(),
        ..Filter::default()
    });
    deployed_page(&mut data, 1, 1);
    assert_eq!(data.status_line(), "1 of 148 deployed");
    deployed_page(&mut data, 0, 0);
    assert_eq!(data.status_line(), "0 of 148 deployed");
}

#[test]
fn given_no_catalog_when_estate_fails_closed_then_status_explains_instead_of_claiming_an_empty_account()
 {
    let mut data = Data::default();
    deployed_page(&mut data, 0, 0);
    let reason =
        "Can't tell which resources are deployed · This database has no AWS service catalog.";
    data.set_estate(Estate::default(), Some(reason.to_owned()));
    assert_eq!(data.status_line(), reason);
    assert!(data.empty_inventory_unavailable());
    data.set_estate(
        Estate {
            nodes: vec![row("111111111111", "AWS::EC2::VPC", "vpc-1")].into(),
            ..Estate::default()
        },
        Some("Couldn't read connections · timeout".to_owned()),
    );
    deployed_page(&mut data, 1, 1);
    assert_eq!(data.status_line(), "1 deployed");
    assert!(!data.empty_inventory_unavailable());
}

#[test]
fn graph_state_reports_actual_edges_and_offline_error_separately() {
    let mut data = Data::default();
    data.set_graph(Graph::default(), Some("connection refused".to_owned()));
    assert!(data.graph_status().contains("Graph offline"));
    data.set_graph(
        Graph {
            nodes: vec![
                row("111111111111", "AWS::EC2::VPC", "vpc-a"),
                row("111111111111", "AWS::EC2::Subnet", "subnet-a"),
            ],
            edges: vec![Edge {
                from: "vpc-key".to_owned(),
                to: "subnet-key".to_owned(),
                label: "CONTAINS".to_owned(),
                provenance: "collector".to_owned(),
            }],
            truncated: false,
            ..Graph::default()
        },
        None,
    );
    assert_eq!(
        data.graph_status(),
        "2 nodes · 1 relationship · collector(1)"
    );
    let mut truncated = data.visual_graph();
    truncated.truncated = true;
    data.set_graph(truncated, None);
    assert!(data.graph_status().contains("neighborhood truncated"));
}

#[test]
fn postgres_graph_fallback_is_identified_as_direct_relationships() {
    let mut data = Data::default();
    data.select_row(row("111111111111", "AWS::EC2::VPC", "vpc-a"));
    data.set_graph(
        Graph {
            nodes: vec![row("111111111111", "AWS::EC2::VPC", "vpc-a")],
            postgres_fallback: true,
            ..Graph::default()
        },
        None,
    );
    assert_eq!(
        data.graph_status(),
        "1 node · 0 relationships · direct relationships only"
    );
}

#[test]
fn mixed_provenance_graph_summary_lists_all_provenances_with_counts() {
    let mut data = Data::default();
    let root = row("111", "AWS::S3::Bucket", "root");
    data.select_row(root);
    let graph = Graph {
        nodes: vec![
            row("111", "AWS::S3::Bucket", "root"),
            row("111", "AWS::EC2::Instance", "a"),
            row("111", "AWS::EC2::Instance", "b"),
        ],
        edges: vec![
            Edge {
                from: "root".to_owned(),
                to: "a".to_owned(),
                label: "depends_on".to_owned(),
                provenance: "model".to_owned(),
            },
            Edge {
                from: "root".to_owned(),
                to: "b".to_owned(),
                label: "depends_on".to_owned(),
                provenance: "observed".to_owned(),
            },
            Edge {
                from: "a".to_owned(),
                to: "b".to_owned(),
                label: "peer".to_owned(),
                provenance: "model".to_owned(),
            },
        ],
        ..Graph::default()
    };
    data.set_graph(graph, None);
    assert!(data.graph_status().contains("model(2)"));
    assert!(data.graph_status().contains("observed(1)"));
    assert!(!data.graph_status().contains("provenance: model"));
    assert!(!data.graph_status().contains("provenance: observed"));
}

#[test]
fn graph_neighbor_can_become_the_selected_resource_without_fabricated_sql_metadata() {
    let mut data = Data::default();
    data.replace_page(
        vec![row("111111111111", "AWS::EC2::VPC", "vpc-a")],
        1,
        false,
    );
    let neighbor = Row {
        account: "111111111111".to_owned(),
        region: "us-east-1".to_owned(),
        kind: "AWS::EC2::Subnet".to_owned(),
        id: "subnet-a".to_owned(),
        name: "subnet-a".to_owned(),
        key: "neighbor-key".to_owned(),
        record_bytes: None,
        content_hash: None,
        first_seen_ms: None,
        last_changed_ms: None,
        tags: Vec::new(),
        tags_truncated: false,
        tag_observation: None,
    };
    data.set_graph(
        Graph {
            nodes: vec![neighbor],
            edges: Vec::new(),
            truncated: false,
            ..Graph::default()
        },
        None,
    );
    assert!(data.select_key("neighbor-key"));
    let selected = data.selected_row();
    assert_eq!(selected.map(|value| value.id.as_str()), Some("subnet-a"));
    assert_eq!(selected.and_then(|value| value.record_bytes), None);
}

#[test]
fn given_scoped_tags_when_selected_and_filtered_then_values_remain_exact_and_separate_from_dependencies()
 {
    let mut tagged = row("111111111111", "AWS::EC2::VPC", "vpc-a");
    tagged.tags = vec![inventory_read::model::ResourceTag {
        key: "owner".into(),
        value: String::new(),
    }];
    let mut data = Data::default();
    data.replace_page(vec![tagged.clone()], 1, false);
    let filter = inventory_read::model::TagFilter {
        key: "owner".into(),
        value: Some(String::new()),
    };
    data.set_tag(Some(filter.clone()));
    assert_eq!(data.filter().tag, Some(filter));
    assert_eq!(data.selected_row(), Some(&tagged));
    let affiliation = cmdb_view::TagAffiliation {
        tag: cmdb_view::ScopedTag {
            account: tagged.account.clone(),
            region: tagged.region.clone(),
            key: "owner".into(),
            value: String::new(),
        },
        provenance: "inventory.tags".into(),
    };
    data.set_graph(
        Graph {
            tag_root: Some(tagged.key.clone()),
            tag_affiliations: vec![affiliation.clone()],
            tags_truncated: true,
            ..Graph::default()
        },
        None,
    );
    assert!(data.visual_graph().edges.is_empty());
    assert_eq!(data.visual_graph().tag_affiliations, vec![affiliation]);
    assert!(data.graph_status().contains("tag affiliations truncated"));
    data.set_graph(Graph::default(), Some("offline".into()));
    assert!(data.clear_selection());
    assert_eq!(data.visual_graph(), Graph::default());
    assert!(!data.graph_status().contains("offline"));
    assert!(!data.graph_status().contains("truncated"));
}

#[test]
fn given_accepted_candidate_filter_when_committed_then_all_owned_fields_replace_atomically() {
    let candidate = Filter {
        class: Default::default(),
        account: Some("111111111111".into()),
        region: Some("us-west-2".into()),
        kind: Some("AWS::EC2::VPC".into()),
        query: "exact query".into(),
        required_tags: vec![inventory_read::model::TagFilter {
            key: "environment".into(),
            value: None,
        }],
        tag: Some(inventory_read::model::TagFilter {
            key: " owner ".into(),
            value: Some(String::new()),
        }),
    };
    let mut data = Data::default();
    data.set_query("obsolete");
    data.set_filter(candidate.clone());
    assert_eq!(data.filter(), &candidate);
    data.set_filter(Filter::default());
    assert_eq!(data.filter(), &Filter::default());
}

#[test]
fn given_graph_candidate_when_looked_up_then_selection_changes_only_on_commit() {
    let first = row("111111111111", "AWS::EC2::VPC", "first");
    let neighbor = row("111111111111", "AWS::EC2::Subnet", "neighbor");
    let mut data = Data::default();
    data.replace_page(vec![first.clone()], 1, false);
    data.set_graph(
        Graph {
            nodes: vec![neighbor.clone()],
            ..Graph::default()
        },
        None,
    );
    let candidate = data.row_for_key(&neighbor.key).cloned();
    assert_eq!(candidate, Some(neighbor.clone()));
    assert_eq!(data.selected_row(), Some(&first));
    assert_eq!(data.row_for_key("missing"), None);
    if let Some(present_candidate) = candidate {
        assert!(data.select_row(present_candidate));
    }
    assert_eq!(data.selected_row(), Some(&neighbor));
    assert!(data.visual_graph().edges.is_empty());
    assert!(!data.select_row(neighbor));
}

#[test]
fn given_accepted_graph_when_request_error_is_reported_then_existing_selection_and_graph_are_retained()
 {
    let selected = row("111111111111", "AWS::EC2::VPC", "selected");
    let mut data = Data::default();
    data.replace_page(vec![selected.clone()], 1, false);
    let accepted = Graph {
        nodes: vec![selected.clone()],
        tag_root: Some(selected.key.clone()),
        tag_affiliations: vec![cmdb_view::TagAffiliation {
            tag: cmdb_view::ScopedTag {
                account: selected.account.clone(),
                region: selected.region.clone(),
                key: "owner".into(),
                value: String::new(),
            },
            provenance: "inventory.tags".into(),
        }],
        ..Graph::default()
    };
    data.set_graph(accepted.clone(), None);
    data.set_graph_error(Some("inventory worker queue is full".into()));
    assert_eq!(data.selected_row(), Some(&selected));
    assert_eq!(data.visual_graph(), accepted);
    assert!(
        data.graph_status()
            .contains("inventory worker queue is full")
    );
    data.set_graph_error(None);
    assert_eq!(data.visual_graph(), accepted);
    assert!(
        !data
            .graph_status()
            .contains("inventory worker queue is full")
    );
}

#[test]
fn given_partial_page_when_next_page_answers_current_filter_then_rows_append_once()
-> Result<(), &'static str> {
    let mut data = Data::default();
    data.replace_page(vec![row("111111111111", "AWS::EC2::VPC", "vpc-a")], 2, true);
    assert!(data.has_more());
    let filter = data.begin_more().ok_or("more rows should be requested")?;
    assert!(
        data.begin_more().is_none(),
        "one next page in flight at a time"
    );
    assert!(data.apply_more(
        &filter,
        vec![row("222222222222", "AWS::EC2::VPC", "vpc-b")],
        true,
        None,
    ));
    assert_eq!(data.visible_len(), 2);
    assert!(data.has_more());
    assert!(!data.apply_more(&filter, Vec::new(), false, None));
    let next_filter = data
        .begin_more()
        .ok_or("cursor should continue even at the refresh total")?;
    assert!(data.apply_more(
        &next_filter,
        vec![row("333333333333", "AWS::EC2::VPC", "vpc-c")],
        false,
        None,
    ));
    assert_eq!(data.visible_len(), 3);
    assert!(data.begin_more().is_none());
    Ok(())
}

#[test]
fn given_next_page_fails_then_loaded_rows_and_continuation_state_are_preserved()
-> Result<(), &'static str> {
    let mut data = Data::default();
    data.replace_page(vec![row("111111111111", "AWS::EC2::VPC", "vpc-a")], 2, true);
    let filter = data.begin_more().ok_or("more rows should be requested")?;
    assert!(data.apply_more(&filter, Vec::new(), true, Some("query timed out".into())));
    assert!(data.has_more());
    assert_eq!(
        data.visible_row(0).map(|row| row.id.as_str()),
        Some("vpc-a")
    );
    assert_eq!(
        data.status_line(),
        "Database error · could not finish loading (1 of 2 loaded) · query timed out · Refresh to retry"
    );
    assert_eq!(data.begin_more(), Some(filter));
    Ok(())
}

#[test]
fn given_next_page_for_replaced_filter_then_it_is_ignored() -> Result<(), &'static str> {
    let mut data = Data::default();
    data.replace_page(vec![row("111111111111", "AWS::EC2::VPC", "vpc-a")], 2, true);
    let stale = data.begin_more().ok_or("more rows should be requested")?;
    data.set_account(Some("222222222222"));
    data.replace_page(
        vec![row("222222222222", "AWS::EC2::VPC", "vpc-b")],
        2,
        false,
    );
    assert!(!data.has_more());
    assert!(!data.apply_more(
        &stale,
        vec![row("111111111111", "AWS::EC2::VPC", "vpc-c")],
        true,
        None
    ));
    assert_eq!(data.visible_len(), 1);
    Ok(())
}

#[test]
fn given_replaced_and_appended_pages_when_observing_facets_then_only_accepted_values_keep_arrival_order()
-> Result<(), &'static str> {
    let mut data = Data::default();
    let first = row("333333333333", "AWS::S3::Bucket", "bucket");
    let second = Row {
        region: "eu-west-1".into(),
        ..row("111111111111", "AWS::EC2::VPC", "vpc")
    };
    let ignored = Row {
        region: "us-west-2".into(),
        ..row("222222222222", "AWS::EC2::Subnet", "subnet")
    };
    data.replace_page(vec![first.clone()], 3, true);
    let filter = data.begin_more().ok_or("missing continuation")?;
    let stale = Filter {
        query: "stale".into(),
        ..filter.clone()
    };
    assert!(!data.apply_more(&stale, vec![ignored.clone()], true, None));
    assert!(data.apply_more(&filter, vec![first, second.clone()], true, None));
    let resolved_filter = data.begin_more().ok_or("missing second continuation")?;
    assert!(data.apply_more(
        &resolved_filter,
        vec![ignored],
        false,
        Some("query failed".into())
    ));
    data.replace_page(vec![second], 1, false);

    assert_eq!(
        data.options(Facet::Account),
        ["333333333333", "111111111111"]
    );
    assert_eq!(data.options(Facet::Region), ["us-east-1", "eu-west-1"]);
    assert_eq!(
        data.options(Facet::Kind),
        ["AWS::S3::Bucket", "AWS::EC2::VPC"]
    );
    Ok(())
}

#[test]
fn facet_counts_cover_every_loaded_page_and_reset_on_a_new_search() -> Result<(), &'static str> {
    let mut data = Data::default();
    let first = row("111111111111", "AWS::EC2::VPC", "vpc-a");
    data.replace_page(
        vec![
            first.clone(),
            row("111111111111", "AWS::S3::Bucket", "bucket"),
        ],
        3,
        true,
    );
    let filter = data.begin_more().ok_or("missing continuation")?;
    assert!(data.apply_more(
        &filter,
        vec![row("222222222222", "AWS::EC2::VPC", "vpc-b")],
        false,
        None
    ));

    assert_eq!(data.facet_count(Facet::Kind, "AWS::EC2::VPC"), Some(2));
    assert_eq!(data.facet_count(Facet::Kind, "AWS::S3::Bucket"), Some(1));
    assert_eq!(data.facet_count(Facet::Account, "111111111111"), Some(2));
    assert_eq!(data.facet_count(Facet::Account, "222222222222"), Some(1));
    assert_eq!(data.facet_count(Facet::Kind, "AWS::Lambda::Function"), None);

    data.replace_page(vec![first], 1, false);
    assert_eq!(data.facet_count(Facet::Kind, "AWS::EC2::VPC"), Some(1));
    assert_eq!(data.facet_count(Facet::Kind, "AWS::S3::Bucket"), None);
    Ok(())
}

#[test]
fn benchmark_filter_only_hides_prefixed_resource_segments_in_deployments() {
    use inventory_assessment::evidence::estate::EstateDisposition;
    let class = super::RecordClass::WithoutBenchmarks;
    let deployed = EstateDisposition::Deployed;
    assert!(!class.includes(deployed, "awsi-bench-123"));
    assert!(!class.includes(
        deployed,
        "arn:aws:events:region:account:rule/awsi-bench-123"
    ));
    assert!(!class.includes(
        deployed,
        "arn:aws:lambda:region:account:function:awsi-bench-123"
    ));
    assert!(class.includes(deployed, "customer-awsi-bench-123"));
    assert!(!class.includes(EstateDisposition::Excluded, "customer"));
    assert!(super::RecordClass::Deployed.includes(deployed, "awsi-bench-123"));
}

#[test]
fn summary_names_records_for_each_inventory_class() {
    for (class, noun) in [
        (RecordClass::All, "inventory record"),
        (RecordClass::Deployed, "resource"),
        (RecordClass::WithoutBenchmarks, "resource"),
        (RecordClass::Excluded, "metadata record"),
        (RecordClass::Unknown, "unclassified record"),
    ] {
        let mut data = Data::default();
        data.set_filter(Filter {
            class,
            ..Filter::default()
        });
        for count in [0, 1, 5] {
            assert_summary_for_count(&mut data, class, noun, count);
        }
    }
}

fn assert_summary_for_count(data: &mut Data, class: RecordClass, noun: &str, count: u64) {
    data.set_counts(Counts {
        resources: count,
        ..Counts::default()
    });
    let suffix = if count == 1 { "" } else { "s" };
    if !class.is_deployment_scope() {
        assert_eq!(data.status_line(), format!("0 of {count} {noun}{suffix}"));
    }
    assert_eq!(
        data.summary(),
        format!("{count} {noun}{suffix} · 0 accounts · 0 Regions · 0 services")
    );
}

#[test]
fn summary_does_not_relabel_previous_counts_during_filter_refresh() {
    let mut data = Data::default();
    data.set_filter(Filter {
        class: RecordClass::All,
        ..Filter::default()
    });
    data.set_counts(Counts {
        resources: 5,
        ..Counts::default()
    });
    assert_eq!(
        data.summary(),
        "5 inventory records · 0 accounts · 0 Regions · 0 services"
    );

    data.set_filter(Filter {
        class: RecordClass::Deployed,
        ..Filter::default()
    });
    data.set_loading(true);
    assert_eq!(data.summary(), "Inventory counts loading…");

    data.set_loading(false);
    data.set_error(Some("snapshot refresh failed".to_owned()));
    assert_eq!(data.summary(), "Current inventory counts unavailable");

    data.set_error(None);
    data.set_counts(Counts {
        resources: 2,
        ..Counts::default()
    });
    assert_eq!(
        data.summary(),
        "2 resources · 0 accounts · 0 Regions · 0 services"
    );
}

#[test]
fn repeated_refresh_restores_the_wanted_key_and_discards_the_fallback_graph()
-> Result<(), &'static str> {
    let mut data = Data::default();
    let wanted = row("111111111111", "AWS::EC2::VPC", "wanted");
    let fallback = row("111111111111", "AWS::EC2::VPC", "fallback");
    data.replace_page(vec![wanted.clone()], 1, false);
    data.replace_page(vec![fallback.clone()], 2, true);
    let stale = data.begin_more().ok_or("missing first continuation")?;
    data.set_loading(true);
    assert!(!data.apply_more(&stale, vec![wanted.clone()], false, None));
    data.set_loading(false);
    let updated = Row {
        name: "updated fallback".into(),
        ..fallback
    };
    data.replace_page(vec![updated.clone()], 2, true);
    assert_eq!(data.selected_row(), Some(&updated));
    data.set_graph(
        Graph {
            nodes: vec![updated],
            ..Graph::default()
        },
        Some("outdated".into()),
    );
    let filter = data.begin_more().ok_or("missing second continuation")?;
    assert!(data.apply_more(&filter, vec![wanted.clone()], false, None));
    assert_eq!(data.selected_row(), Some(&wanted));
    assert_eq!(data.graph, Graph::default());
    assert_eq!(data.graph_error, None);
    Ok(())
}

#[test]
fn final_page_without_the_wanted_key_keeps_the_fallback_and_stops_waiting()
-> Result<(), &'static str> {
    let mut data = Data::default();
    let wanted = row("111111111111", "AWS::EC2::VPC", "wanted");
    let fallback = row("111111111111", "AWS::EC2::VPC", "fallback");
    data.replace_page(vec![wanted.clone()], 1, false);
    data.replace_page(vec![fallback.clone()], 2, true);
    let filter = data.begin_more().ok_or("missing continuation")?;
    let graph = Graph {
        nodes: vec![fallback.clone()],
        ..Graph::default()
    };
    data.set_graph(graph.clone(), None);
    assert!(data.apply_more(
        &filter,
        vec![row("222222222222", "AWS::EC2::VPC", "wanted")],
        false,
        None
    ));
    assert_eq!(data.selected_row(), Some(&fallback));
    assert_eq!(data.graph, graph);
    data.replace_page(vec![wanted, fallback.clone()], 2, false);
    assert_eq!(data.selected_row(), Some(&fallback));
    Ok(())
}

#[test]
fn later_page_respects_deselection_and_explicit_fallback_choice() -> Result<(), &'static str> {
    for clear in [false, true] {
        let mut data = Data::default();
        let fallback = row("111111111111", "AWS::EC2::VPC", "fallback");
        data.set_query("exact");
        data.replace_page(vec![fallback.clone()], 2, true);
        let filter = data.begin_more().ok_or("missing continuation")?;
        if clear {
            assert!(data.choose_no_selection());
        } else {
            assert!(!data.select_row(fallback.clone()));
        }
        assert!(data.apply_more(
            &filter,
            vec![row("111111111111", "AWS::EC2::VPC", "exact")],
            false,
            None
        ));
        assert_eq!(data.selected_row(), (!clear).then_some(&fallback));
    }
    Ok(())
}

#[test]
fn exact_api_only_match_yields_to_the_matching_resource_on_a_later_page() -> Result<(), &'static str>
{
    let mut data = Data::default();
    let api = row("111111111111", "AWS::ApiOnly::Ec2TagDescription", "vpc-1");
    let resource = row("111111111111", "AWS::EC2::VPC", "vpc-1");
    data.set_query("vpc-1");
    data.replace_page(vec![api.clone()], 2, true);
    assert_eq!(data.selected_row(), Some(&api));
    let filter = data.begin_more().ok_or("missing continuation")?;
    assert!(data.apply_more(&filter, vec![resource.clone()], false, None));
    assert_eq!(data.selected_row(), Some(&resource));
    Ok(())
}
