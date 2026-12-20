use super::*;

#[test]
fn svg_is_stable_self_contained_and_preserves_typed_map_evidence()
-> Result<(), Box<dyn std::error::Error>> {
    let nodes = [key("node-b<&\"'")?, key("node-a")?, key("\"><script>&")?];
    let edges = [
        edge("node-a", "node-b<&\"'", "owns")?,
        unresolved("node-b<&\"'", "not-in-snapshot<&>", "claims")?,
    ];
    let evidence = [finding(9)?];
    let canonical_graph = graph(&nodes, &edges, &evidence, SnapshotCoverage::Complete)?;
    let first = render_svg(&canonical_graph, RenderLimits::default())?;
    let second = render_svg(&canonical_graph, RenderLimits::default())?;
    let reordered_nodes = [key("\"><script>&")?, key("node-a")?, key("node-b<&\"'")?];
    let reordered_edges = [
        unresolved("node-b<&\"'", "not-in-snapshot<&>", "claims")?,
        edge("node-a", "node-b<&\"'", "owns")?,
    ];
    let reordered_graph = graph(
        &reordered_nodes,
        &reordered_edges,
        &evidence,
        SnapshotCoverage::Complete,
    )?;
    assert_eq!(first, second);
    assert_eq!(
        first,
        render_svg(&reordered_graph, RenderLimits::default())?
    );
    let representative = renderable_svg()?;
    assert!(representative.starts_with("<?xml version=\"1.0\""));
    assert!(!representative.contains("<script"));
    assert!(first.starts_with(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<svg xmlns=\"http://www.w3.org/2000/svg\""
    ));
    assert!(!first.contains("<script"));
    let parsed = collect_xml(&first)?;
    let view_box = parsed
        .attributes
        .get(&("svg".to_owned(), "viewBox".to_owned()))
        .and_then(|values| values.first())
        .ok_or("missing viewBox")?;
    let measured = view_box.split_whitespace().skip(2).collect::<Vec<_>>();
    assert_eq!(
        parsed
            .attributes
            .get(&("svg".to_owned(), "width".to_owned()))
            .and_then(|values| values.first())
            .map(String::as_str),
        measured.first().copied()
    );
    assert_eq!(
        parsed
            .attributes
            .get(&("svg".to_owned(), "height".to_owned()))
            .and_then(|values| values.first())
            .map(String::as_str),
        measured.get(1).copied()
    );
    assert!(!parsed.element_names.contains("script"));
    let expected_nodes = BTreeSet::from([
        (
            "123456789012".to_owned(),
            "us-east-1".to_owned(),
            "aws::ec2::instance".to_owned(),
            "node-a".to_owned(),
        ),
        (
            "123456789012".to_owned(),
            "us-east-1".to_owned(),
            "aws::ec2::instance".to_owned(),
            "node-b<&\"'".to_owned(),
        ),
        (
            "123456789012".to_owned(),
            "us-east-1".to_owned(),
            "aws::ec2::instance".to_owned(),
            "\"><script>&".to_owned(),
        ),
    ]);
    let actual_nodes: BTreeSet<_> = parsed
        .element_attributes
        .iter()
        .filter(|(_, attributes)| {
            attributes
                .get("class")
                .is_some_and(|class| class.starts_with("node "))
        })
        .map(|(_, attributes)| {
            (
                attributes.get("data-account").cloned().unwrap_or_default(),
                attributes.get("data-region").cloned().unwrap_or_default(),
                attributes.get("data-kind").cloned().unwrap_or_default(),
                attributes
                    .get("data-resource-id")
                    .cloned()
                    .unwrap_or_default(),
            )
        })
        .collect();
    assert_eq!(actual_nodes, expected_nodes);
    assert!(
        parsed
            .element_attributes
            .values()
            .filter(|attributes| attributes
                .get("class")
                .is_some_and(|class| class.starts_with("node ")))
            .all(|attributes| attributes
                .get("data-change")
                .is_some_and(|change| change == "unknown"))
    );
    let expected_edges = BTreeSet::from([
        (
            "node-a".to_owned(),
            "node-b<&\"'".to_owned(),
            "owns".to_owned(),
            "verified resolved".to_owned(),
            "resource".to_owned(),
        ),
        (
            "node-b<&\"'".to_owned(),
            "not-in-snapshot<&>".to_owned(),
            "claims".to_owned(),
            "unresolved".to_owned(),
            "reference".to_owned(),
        ),
    ]);
    let actual_edges: BTreeSet<_> = parsed
        .element_attributes
        .values()
        .filter(|attributes| {
            attributes
                .get("class")
                .is_some_and(|class| class.starts_with("edge "))
        })
        .map(|attributes| {
            (
                attributes
                    .get("data-source-id")
                    .cloned()
                    .unwrap_or_default(),
                attributes
                    .get("data-target-value")
                    .cloned()
                    .unwrap_or_default(),
                attributes.get("data-relation").cloned().unwrap_or_default(),
                attributes.get("data-status").cloned().unwrap_or_default(),
                attributes
                    .get("data-target-kind")
                    .cloned()
                    .unwrap_or_default(),
            )
        })
        .collect();
    assert_eq!(actual_edges, expected_edges);
    for attributes in parsed.element_attributes.values().filter(|attributes| {
        attributes
            .get("class")
            .is_some_and(|class| class.starts_with("edge "))
    }) {
        let target = attributes
            .get("data-target-value")
            .map(String::as_str)
            .unwrap_or_default();
        assert!(parsed.texts.iter().any(|text| text.contains(target)));
    }
    let expected_resource_ids: BTreeSet<_> =
        expected_nodes.iter().map(|node| node.3.clone()).collect();
    let observed_resource_ids: BTreeSet<_> = parsed
        .element_attributes
        .values()
        .filter(|attributes| {
            attributes
                .get("class")
                .is_some_and(|class| class.starts_with("node "))
        })
        .filter_map(|attributes| attributes.get("data-resource-id").cloned())
        .collect();
    let expected_node_labels: BTreeSet<_> = canonical_graph
        .nodes()
        .iter()
        .map(|node| {
            format!(
                "{} / {} / {} / {}",
                node.account.as_str(),
                node.region.as_str(),
                node.kind.as_str(),
                node.id.as_str()
            )
        })
        .collect();
    let actual_node_labels: BTreeSet<_> = parsed.identity_texts.iter().cloned().collect();
    assert_eq!(actual_node_labels, expected_node_labels);
    assert_eq!(observed_resource_ids, expected_resource_ids);
    let node_elements: BTreeSet<_> = parsed
        .element_attributes
        .iter()
        .filter(|(_, attributes)| {
            attributes
                .get("class")
                .is_some_and(|class| class.starts_with("node "))
        })
        .map(|(id, _)| id.clone())
        .collect();
    assert_eq!(node_elements.len(), expected_nodes.len());
    assert!(node_elements.iter().all(|id| {
        id.strip_prefix("resource-")
            .and_then(|suffix| suffix.rsplit_once('-'))
            .is_some_and(|(digest, index)| digest.len() == 64 && index.parse::<usize>().is_ok())
    }));
    let relationship_elements: BTreeSet<_> = parsed
        .element_attributes
        .iter()
        .filter(|(_, attributes)| {
            attributes
                .get("class")
                .is_some_and(|class| class.starts_with("edge "))
        })
        .map(|(id, _)| id.clone())
        .collect();
    assert_eq!(relationship_elements.len(), expected_edges.len());
    assert!(relationship_elements.iter().all(|id| {
        id.strip_prefix("relationship-")
            .and_then(|suffix| suffix.split_once('-'))
            .is_some_and(|(digest, index)| digest.len() == 64 && index.parse::<usize>().is_ok())
    }));
    for (id, attributes) in parsed.element_attributes.iter().filter(|(_, attributes)| {
        attributes
            .get("class")
            .is_some_and(|class| class.starts_with("edge "))
    }) {
        assert!(id.strip_prefix("relationship-").and_then(|suffix| suffix.split_once('-'))
            .is_some_and(|(digest, index)| digest.len() == 64 && index.parse::<usize>().is_ok()));
        let decoded_source = (
            attributes
                .get("data-source-account")
                .cloned()
                .unwrap_or_default(),
            attributes
                .get("data-source-region")
                .cloned()
                .unwrap_or_default(),
            attributes
                .get("data-source-kind")
                .cloned()
                .unwrap_or_default(),
            attributes
                .get("data-source-id")
                .cloned()
                .unwrap_or_default(),
        );
        assert!(expected_nodes.contains(&decoded_source));
        let target = attributes
            .get("data-target-value")
            .cloned()
            .unwrap_or_default();
        assert!(target == "node-b<&\"'" || target == "not-in-snapshot<&>");
        assert_eq!(
            attributes.get("data-target-account").map(String::as_str),
            Some("123456789012")
        );
        assert_eq!(
            attributes.get("data-target-region").map(String::as_str),
            Some("us-east-1")
        );
        assert_eq!(
            attributes
                .get("data-target-resource-kind")
                .map(String::as_str),
            Some("aws::ec2::instance")
        );
        let expected_status = if target == "node-b<&\"'" {
            "verified resolved"
        } else {
            "unresolved"
        };
        assert_eq!(
            attributes.get("data-status").map(String::as_str),
            Some(expected_status)
        );
        let expected_kind = if expected_status == "verified resolved" {
            "resource"
        } else {
            "reference"
        };
        assert_eq!(
            attributes.get("data-target-kind").map(String::as_str),
            Some(expected_kind)
        );
    }
    assert!(parsed.texts.iter().any(|text| text.contains("node-b<&\"'")));
    assert!(parsed.texts.iter().any(|text| text.contains("owns")));
    assert!(
        parsed
            .texts
            .iter()
            .any(|text| text.contains("\"><script>&"))
    );
    assert!(
        parsed
            .texts
            .iter()
            .any(|text| text.contains("not-in-snapshot<&>"))
    );
    assert!(parsed.texts.iter().any(|text| text.contains("claims")));
    assert!(parsed.texts.iter().any(|text| text.contains("evidence-a")));
    assert!(
        parsed
            .texts
            .iter()
            .any(|text| text.contains("evidence<&>key"))
    );
    assert!(
        parsed
            .texts
            .iter()
            .any(|text| text.contains("unresolved<&>-evidence"))
    );
    assert_eq!(
        parsed
            .ids
            .iter()
            .filter(|id| id.starts_with("relationship-evidence-"))
            .count(),
        3
    );
    assert!(first.contains("evidence&lt;&amp;&gt;key"));
    assert!(first.contains("unresolved&lt;&amp;&gt;-evidence"));
    assert!(
        parsed
            .attributes
            .get(&("metadata".to_owned(), "data-reference-value".to_owned()))
            .is_some_and(|values| values.iter().any(|value| value == "not-in-snapshot<&>"))
    );
    assert!(
        parsed
            .attributes
            .get(&("g".to_owned(), "data-rule".to_owned()))
            .is_some_and(|values| values.iter().any(|value| value == "6d61703c263e72756c6522"))
    );
    assert!(
        parsed
            .attributes
            .get(&("g".to_owned(), "data-version".to_owned()))
            .is_some_and(|values| values.iter().any(|value| value == "762231"))
    );
    assert!(
        parsed
            .attributes
            .get(&("g".to_owned(), "data-subject".to_owned()))
            .is_some_and(|values| values.iter().any(|value| value == "7375626a6563743c263e22"))
    );
    assert!(
        parsed
            .attributes
            .get(&("g".to_owned(), "data-evidence-reference".to_owned()))
            .is_some_and(|values| values.iter().any(|value| value.len() == 64))
    );
    assert!(
        parsed
            .attributes
            .get(&("g".to_owned(), "data-observed-at-ms".to_owned()))
            .is_some_and(|values| values.iter().any(|value| value == "123465"))
    );
    assert!(
        parsed
            .attributes
            .get(&("g".to_owned(), "data-confidence-permille".to_owned()))
            .is_some_and(|values| values.iter().any(|value| value == "901"))
    );
    assert!(
        parsed
            .attributes
            .get(&("g".to_owned(), "data-amount-micros".to_owned()))
            .is_some_and(|values| values.iter().any(|value| value == "230000"))
    );
    assert!(parsed.ids.contains("arrowhead"));
    assert_eq!(
        parsed
            .ids
            .iter()
            .filter(|id| id.starts_with("resource-"))
            .count(),
        expected_nodes.len()
    );
    assert_eq!(
        parsed
            .ids
            .iter()
            .filter(|id| {
                id.strip_prefix("relationship-")
                    .and_then(|suffix| suffix.split_once('-'))
                    .is_some_and(|(digest, index)| {
                        digest.len() == 64 && index.parse::<usize>().is_ok()
                    })
            })
            .count(),
        expected_edges.len()
    );
    let finding_ids: BTreeSet<_> = parsed
        .ids
        .iter()
        .filter(|id| id.starts_with("finding-") && !id.contains("provenance"))
        .cloned()
        .collect();
    assert_eq!(finding_ids.len(), evidence.len());
    assert!(finding_ids.iter().all(|id| {
        id.strip_prefix("finding-")
            .and_then(|suffix| suffix.split_once('-'))
            .is_some_and(|(digest, index)| digest.len() == 64 && index.parse::<usize>().is_ok())
    }));
    Ok(())
}
