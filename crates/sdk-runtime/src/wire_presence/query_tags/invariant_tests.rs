use super::{Malformed, scan};

#[test]
fn depth_limit_admits_32_open_elements_and_rejects_the_33rd()
-> Result<(), Box<dyn std::error::Error>> {
    let nested = |depth: usize| {
        format!(
            "<ListRoleTagsResponse><ListRoleTagsResult>{}{}<Tags/></ListRoleTagsResult></ListRoleTagsResponse>",
            "<N>".repeat(depth),
            "</N>".repeat(depth)
        )
    };
    let evidence = scan(nested(30).as_bytes())?;
    assert_eq!((evidence.tags, evidence.truncated), (true, false));
    assert!(matches!(scan(nested(31).as_bytes()), Err(Malformed)));
    Ok(())
}

#[test]
fn evidence_requires_result_matching_operation_name() -> Result<(), Box<dyn std::error::Error>> {
    for (root, inner, tags, truncated) in [
        (
            "Wrap",
            "<Result><Tags/><Marker>m</Marker><IsTruncated>true</IsTruncated></Result>",
            false,
            false,
        ),
        (
            "AResponse",
            "<BResult><Tags/><Marker>m</Marker><IsTruncated>true</IsTruncated></BResult>",
            false,
            false,
        ),
        (
            "AResponse",
            "<AResult><Tags/><IsTruncated>false</IsTruncated></AResult>",
            true,
            true,
        ),
    ] {
        let body = format!("<{root}>{inner}</{root}>");
        let evidence = scan(body.as_bytes())?;
        if evidence.tags != tags || evidence.truncated != truncated {
            return Err(format!("binding mismatch for {root} with {inner}").into());
        }
    }
    Ok(())
}

#[test]
fn nil_attribute_value_is_strictly_false_or_zero() -> Result<(), Box<dyn std::error::Error>> {
    for (value, allowed) in [
        ("false", true),
        ("0", true),
        ("1", false),
        ("TRUE", false),
        ("true", false),
        ("", false),
    ] {
        let body = format!(
            "<ListRoleTagsResponse><ListRoleTagsResult><Tags nil='{value}'/><IsTruncated>false</IsTruncated></ListRoleTagsResult></ListRoleTagsResponse>"
        );
        let result = scan(body.as_bytes());
        if allowed {
            let evidence = result?;
            assert_eq!((evidence.tags, evidence.truncated), (true, true));
        } else {
            assert!(matches!(result, Err(Malformed)), "{value}");
        }
    }
    let structural = "<ListRoleTagsResponse nil='1'><ListRoleTagsResult><Tags/></ListRoleTagsResult></ListRoleTagsResponse>";
    if !scan(structural.as_bytes())?.tags {
        return Err("nil on structural elements must stay ignored".into());
    }
    Ok(())
}

#[test]
fn incomplete_second_member_invalidates_tags_without_losing_truncation() -> Result<(), Malformed> {
    for (fields, complete) in [
        ("<Key/><Value/>", true),
        ("<Key/>", false),
        ("<Value/>", false),
    ] {
        let body = format!(
            "<AResponse><AResult><Tags><member><Key>a</Key><Value>b</Value></member><member>{fields}</member></Tags><IsTruncated>false</IsTruncated></AResult></AResponse>"
        );
        let evidence = scan(body.as_bytes())?;
        assert_eq!(
            (evidence.tags, evidence.truncated),
            (complete, true),
            "{fields}"
        );
    }
    Ok(())
}
