use super::*;
use minicbor::{Decoder, data::Type};

#[tokio::test]
async fn given_agreement_search_when_fake_transport_pages_then_required_filter_survives_resume()
-> TestResult {
    let compiled = compiled()?;
    let catalog = RuntimeCatalog::from_bytes(&compiled)?;
    let scenario = seeded(&catalog).await?;
    let (inner_scenario, seen) = scenario
        .drain(&catalog, "marketplace-agreement", |_, _, wire, resumed| {
            respond(wire, resumed)
        })
        .await?;
    assert_eq!(seen.get("SearchAgreements"), Some(&8));
    assert_agreements(&inner_scenario).await?;
    assert_complete(&inner_scenario).await
}

#[tokio::test]
async fn given_empty_agreement_search_when_fake_transport_returns_no_matches_then_scope_completes()
-> TestResult {
    let compiled = compiled()?;
    let catalog = RuntimeCatalog::from_bytes(&compiled)?;
    let scenario = seeded(&catalog).await?;
    let (inner_scenario, seen) = scenario
        .drain(&catalog, "marketplace-agreement", |_, _, wire, resumed| {
            assert!(!resumed);
            assert_input(wire, resumed)?;
            Ok(json!({"agreementViewSummaries":[]}))
        })
        .await?;
    assert_eq!(seen.get("SearchAgreements"), Some(&4));
    inner_scenario
        .assert_ids_at("AWS::ApiOnly::MarketplaceAgreement", "global", vec![])
        .await?;
    assert_complete(&inner_scenario).await
}

fn respond(wire: &http::Request<bytes::Bytes>, resumed: bool) -> TestResult<Json> {
    let branch = assert_input(wire, resumed)?;
    let id = format!("{branch}-{}", if resumed { "two" } else { "one" });
    let mut response = json!({"agreementViewSummaries":[{"agreementId":id}]});
    if !resumed {
        response["nextToken"] = json!(format!("{branch}-next"));
    }
    Ok(response)
}

async fn assert_agreements(scenario: &Scenario<'_, '_>) -> TestResult {
    scenario
        .assert_ids_at(
            "AWS::ApiOnly::MarketplaceAgreement",
            "global",
            [
                "PurchaseAgreement-Acceptor-one",
                "PurchaseAgreement-Acceptor-two",
                "PurchaseAgreement-Proposer-one",
                "PurchaseAgreement-Proposer-two",
                "PrincipalPurchaseAgreement-Acceptor-one",
                "PrincipalPurchaseAgreement-Acceptor-two",
                "PrincipalPurchaseAgreement-Proposer-one",
                "PrincipalPurchaseAgreement-Proposer-two",
            ]
            .map(str::to_owned)
            .into(),
        )
        .await
}

fn compiled() -> TestResult<Vec<u8>> {
    Ok(crate::consumer_fixture::compile(
        "marketplace-agreement",
        "2020-03-01",
        &["SearchAgreements"],
    )?
    .bytes)
}

async fn seeded<'a, 'catalog>(
    catalog: &'a RuntimeCatalog<'catalog>,
) -> TestResult<Scenario<'a, 'catalog>> {
    let scenario = Scenario::new(catalog, "marketplace-required-filter").await?;
    let plan = catalog
        .lookup("marketplace-agreement", "SearchAgreements")
        .ok_or("missing SearchAgreements")?;
    let mut work = Vec::new();
    crate::execution::draining::append_plan_work(
        &crate::execution::draining::RootScopeInput {
            account: &scenario.account,
            home: &scenario.home,
            sweep: &scenario.sweep,
            regions: &[Region::Global],
        },
        plan,
        &mut work,
    )?;
    scenario.store.seed_works(&work).await?;
    Ok(scenario)
}

async fn assert_complete(scenario: &Scenario<'_, '_>) -> TestResult {
    let summary = scenario.store.sweep_summary(&scenario.sweep).await?;
    assert_eq!((summary.complete_scopes, summary.failed_scopes), (4, 0));
    Ok(())
}

fn assert_input(wire: &http::Request<bytes::Bytes>, resumed: bool) -> TestResult<String> {
    assert_eq!(wire.method(), http::Method::POST);
    assert_eq!(
        wire.uri().path(),
        "/service/AWSMPCommerceService_v20200301/operation/SearchAgreements"
    );
    assert_eq!(
        wire.headers().get("smithy-protocol"),
        Some(&http::HeaderValue::from_static("rpc-v2-cbor"))
    );
    let actual = decode_input(wire.body())?;
    let party = match actual.pointer("/filters/1/values/0").and_then(Json::as_str) {
        Some("Acceptor") => "Acceptor",
        Some("Proposer") => "Proposer",
        _ => return Err("invalid or missing agreement party filter".into()),
    };
    let agreement = match actual.pointer("/filters/0/values/0").and_then(Json::as_str) {
        Some("PurchaseAgreement") => "PurchaseAgreement",
        Some("PrincipalPurchaseAgreement") => "PrincipalPurchaseAgreement",
        _ => return Err("invalid or missing agreement type filter".into()),
    };
    let branch = format!("{agreement}-{party}");
    let mut expected = json!({"maxResults":50,"filters":[
        {"name":"AgreementType","values":[agreement]},
        {"name":"PartyType","values":[party]}
    ]});
    if resumed {
        expected["nextToken"] = json!(format!("{branch}-next"));
    }
    assert_eq!(actual, expected);
    Ok(branch)
}

fn decode_input(body: &[u8]) -> TestResult<Json> {
    let mut decoder = Decoder::new(body);
    let mut remaining = decoder.map()?;
    let mut fields = serde_json::Map::new();
    while has_next(&mut decoder, &mut remaining)? {
        let name = decoder.str()?.to_owned();
        let value = match name.as_str() {
            "filters" => decode_filter(&mut decoder)?,
            "maxResults" => json!(decoder.u64()?),
            "nextToken" => json!(decoder.str()?),
            _ => return Err("unexpected search input member".into()),
        };
        assert_eq!(fields.insert(name, value), None);
    }
    if remaining.is_none() {
        decoder.skip()?;
    }
    assert_eq!(decoder.position(), body.len());
    Ok(Json::Object(fields))
}

fn decode_filter(decoder: &mut Decoder<'_>) -> TestResult<Json> {
    let mut remaining = decoder.array()?;
    let mut filters = Vec::new();
    while has_next(decoder, &mut remaining)? {
        filters.push(decode_filter_item(decoder)?);
    }
    if remaining.is_none() {
        decoder.skip()?;
    }
    Ok(Json::Array(filters))
}

fn decode_filter_item(decoder: &mut Decoder<'_>) -> TestResult<Json> {
    let mut remaining = decoder.map()?;
    let mut fields = serde_json::Map::new();
    while has_next(decoder, &mut remaining)? {
        let name = decoder.str()?.to_owned();
        let value = match name.as_str() {
            "name" => json!(decoder.str()?),
            "values" => decode_values(decoder)?,
            _ => return Err("unexpected filter member".into()),
        };
        assert_eq!(fields.insert(name, value), None);
    }
    if remaining.is_none() {
        decoder.skip()?;
    }
    Ok(Json::Object(fields))
}

fn decode_values(decoder: &mut Decoder<'_>) -> TestResult<Json> {
    let mut remaining = decoder.array()?;
    let mut values = Vec::new();
    while has_next(decoder, &mut remaining)? {
        values.push(json!(decoder.str()?));
    }
    if remaining.is_none() {
        decoder.skip()?;
    }
    Ok(Json::Array(values))
}

fn has_next(decoder: &mut Decoder<'_>, remaining: &mut Option<u64>) -> TestResult<bool> {
    match remaining {
        Some(count) if *count == 0 => Ok(false),
        Some(count) => {
            *count -= 1;
            Ok(true)
        }
        None => Ok(decoder.datatype()? != Type::Break),
    }
}
