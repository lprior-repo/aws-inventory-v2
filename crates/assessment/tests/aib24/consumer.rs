use super::{
    assert_compute_mutation_rejected, cur2_row, ec2_cur2_row, json_bool, json_compute_product,
    json_key_mut, json_pointer, json_pointer_mut, json_str, json_u64, require, require_eq,
    with_complete_graph,
};
use inventory_assessment::evidence::view::ViewBuilder;
use inventory_assessment::finance::gpu_sagemaker_spend::{
    ComputeProduct, ComputeSpendAttribution, aggregate_reconciled_gpu_sagemaker,
};
use inventory_assessment::report::json::{
    AssessmentJsonPublication, decode as decode_assessment_json, encode as encode_assessment_json,
};
use std::error::Error;

#[test]
fn recognized_then_unrecognized_product_replaces_consumer_publication() -> Result<(), Box<dyn Error>>
{
    with_complete_graph(|catalog, graph, index| {
        let accepted = [ec2_cur2_row(1, "BoxUsage:p3.2xlarge", "1.0000000000")];
        let accepted_spend =
            aggregate_reconciled_gpu_sagemaker("gpu-accepted", &accepted, catalog, graph, index)?;
        let accepted_totals = accepted_spend.totals();
        let accepted_first = accepted_totals
            .first()
            .ok_or("accepted compute report must have one total")?;
        require_eq(accepted_totals.len(), 1, "accepted compute total count")?;
        require_eq(
            accepted_first.product(),
            ComputeProduct::Ec2Gpu,
            "accepted compute product",
        )?;
        require_eq(
            accepted_first.spend().scaled_units(),
            10_000_000_000,
            "accepted compute spend",
        )?;
        require_eq(
            accepted_spend
                .attribution()
                .map(|coverage| coverage.matched_lines()),
            Some(1),
            "accepted matched line count",
        )?;

        let mut accepted_builder = ViewBuilder::new();
        accepted_builder.publish_compute_finance_attribution(&accepted_spend)?;
        let accepted_json = encode_assessment_json(&accepted_builder.finish())?;
        let accepted_publication = decode_assessment_json(&accepted_json)?;
        let accepted_report = accepted_publication
            .compute_finance_attribution()
            .ok_or("accepted compute report missing")?;
        let accepted_keys = json_pointer(accepted_report, &["keys"])?
            .as_array()
            .ok_or("accepted compute keys must be an array")?;
        require_eq(accepted_keys.len(), 1, "accepted compute key count")?;
        let accepted_key = accepted_keys
            .first()
            .ok_or("accepted compute key missing")?;
        require_eq(
            json_str(accepted_report, &["state"])?,
            "complete",
            "accepted publication state",
        )?;
        require_eq(
            json_u64(accepted_report, &["evidence", "matched_lines"])?,
            1,
            "accepted publication matched lines",
        )?;
        require_eq(
            json_u64(accepted_report, &["evidence", "unresolved_lines"])?,
            0,
            "accepted publication unresolved lines",
        )?;
        let accepted_service_totals = json_pointer(accepted_report, &["totals"])?
            .as_array()
            .ok_or("accepted compute totals must be an array")?;
        require_eq(
            accepted_service_totals.len(),
            1,
            "accepted compute service total count",
        )?;
        let accepted_service_total = accepted_service_totals
            .first()
            .ok_or("accepted compute service total missing")?;
        require_eq(
            json_str(accepted_service_total, &["currency"])?,
            "USD",
            "accepted service total currency",
        )?;
        require_eq(
            json_str(accepted_service_total, &["state"])?,
            "complete",
            "accepted service total state",
        )?;
        require_eq(
            json_u64(accepted_service_total, &["observed_lines"])?,
            1,
            "accepted service total observed lines",
        )?;
        require_eq(
            json_u64(accepted_service_total, &["matched_lines"])?,
            1,
            "accepted service total matched lines",
        )?;
        require_eq(
            json_u64(accepted_service_total, &["unresolved_lines"])?,
            0,
            "accepted service total unresolved lines",
        )?;
        require_eq(
            json_str(accepted_service_total, &["observed_scaled_units"])?,
            "10000000000",
            "accepted service total observed units",
        )?;
        require_eq(
            json_str(accepted_service_total, &["matched_scaled_units"])?,
            "10000000000",
            "accepted service total matched units",
        )?;
        require_eq(
            json_str(accepted_service_total, &["unresolved_scaled_units"])?,
            "0",
            "accepted service total unresolved units",
        )?;
        require_eq(
            json_str(accepted_key, &["service"])?,
            "AmazonEC2",
            "accepted key service",
        )?;
        require_eq(
            json_str(accepted_key, &["product"])?,
            "ec2_gpu",
            "accepted key product",
        )?;
        require_eq(
            json_str(accepted_key, &["observed_scaled_units"])?,
            "10000000000",
            "accepted key observed units",
        )?;
        require_eq(
            json_str(accepted_key, &["matched_scaled_units"])?,
            "10000000000",
            "accepted key matched units",
        )?;

        let adverse = [ec2_cur2_row(2, "XX-BoxUsage:p3.2xlarge", "5.0000000000")];
        let adverse_spend =
            aggregate_reconciled_gpu_sagemaker("gpu-adverse", &adverse, catalog, graph, index)?;
        let adverse_totals = adverse_spend.totals();
        let adverse_total = adverse_totals
            .first()
            .ok_or("adverse compute report must have one total")?;
        require_eq(adverse_totals.len(), 1, "adverse compute total count")?;
        require_eq(
            adverse_total.product(),
            ComputeProduct::Unclassified,
            "adverse compute product",
        )?;
        require_eq(
            adverse_total.spend().scaled_units(),
            50_000_000_000,
            "adverse compute spend",
        )?;
        let adverse_sources = adverse_total.sources();
        let adverse_source = adverse_sources
            .first()
            .ok_or("adverse total must have one source")?;
        require(
            matches!(
                adverse_source.attribution(),
                ComputeSpendAttribution::Matched(_)
            ),
            "adverse source must retain matched attribution",
        )?;
        let adverse_coverage = adverse_spend
            .attribution()
            .ok_or("adverse attribution coverage missing")?;
        require_eq(
            adverse_coverage.matched_lines(),
            0,
            "adverse coverage matched lines",
        )?;
        require_eq(
            adverse_coverage.unresolved_lines(),
            1,
            "adverse coverage unresolved lines",
        )?;

        let mut builder = ViewBuilder::new();
        builder.publish_compute_finance_attribution(&accepted_spend)?;
        builder.publish_compute_finance_attribution(&adverse_spend)?;
        let adverse_json = encode_assessment_json(&builder.finish())?;
        let adverse_publication = decode_assessment_json(&adverse_json)?;
        let adverse_report = adverse_publication
            .compute_finance_attribution()
            .ok_or("adverse compute report missing")?;
        require_eq(
            json_str(adverse_report, &["state"])?,
            "partial",
            "adverse publication state",
        )?;
        require_eq(
            json_bool(adverse_report, &["complete_attribution"])?,
            false,
            "adverse complete attribution flag",
        )?;
        require_eq(
            json_u64(adverse_report, &["evidence", "observed_lines"])?,
            1,
            "adverse publication observed lines",
        )?;
        require_eq(
            json_u64(adverse_report, &["evidence", "matched_lines"])?,
            0,
            "adverse publication matched lines",
        )?;
        require_eq(
            json_u64(adverse_report, &["evidence", "unresolved_lines"])?,
            1,
            "adverse publication unresolved lines",
        )?;
        let adverse_service_totals = json_pointer(adverse_report, &["totals"])?
            .as_array()
            .ok_or("adverse compute totals must be an array")?;
        require_eq(
            adverse_service_totals.len(),
            1,
            "adverse compute service total count",
        )?;
        let adverse_service_total = adverse_service_totals
            .first()
            .ok_or("adverse compute service total missing")?;
        require_eq(
            json_str(adverse_service_total, &["currency"])?,
            "USD",
            "adverse service total currency",
        )?;
        require_eq(
            json_str(adverse_service_total, &["state"])?,
            "partial",
            "adverse service total state",
        )?;
        require_eq(
            json_u64(adverse_service_total, &["observed_lines"])?,
            1,
            "adverse service total observed lines",
        )?;
        require_eq(
            json_u64(adverse_service_total, &["matched_lines"])?,
            0,
            "adverse service total matched lines",
        )?;
        require_eq(
            json_u64(adverse_service_total, &["unresolved_lines"])?,
            1,
            "adverse service total unresolved lines",
        )?;
        require_eq(
            json_str(adverse_service_total, &["observed_scaled_units"])?,
            "50000000000",
            "adverse service total observed units",
        )?;
        require_eq(
            json_str(adverse_service_total, &["matched_scaled_units"])?,
            "0",
            "adverse service total matched units",
        )?;
        require_eq(
            json_str(adverse_service_total, &["unresolved_scaled_units"])?,
            "50000000000",
            "adverse service total unresolved units",
        )?;
        let adverse_keys = json_pointer(adverse_report, &["keys"])?
            .as_array()
            .ok_or("adverse compute keys must be an array")?;
        require_eq(adverse_keys.len(), 1, "adverse compute key count")?;
        let adverse_key = adverse_keys.first().ok_or("adverse compute key missing")?;
        require_eq(
            json_str(adverse_key, &["usage"])?,
            "XX-BoxUsage:p3.2xlarge",
            "adverse key usage",
        )?;
        require_eq(
            json_str(adverse_key, &["product"])?,
            "unclassified",
            "adverse key product",
        )?;
        require_eq(
            json_str(adverse_key, &["observed_scaled_units"])?,
            "50000000000",
            "adverse key observed units",
        )?;
        require_eq(
            json_str(adverse_key, &["matched_scaled_units"])?,
            "0",
            "adverse key matched units",
        )?;
        require_eq(
            json_str(adverse_key, &["unresolved_scaled_units"])?,
            "50000000000",
            "adverse key unresolved units",
        )?;
        let source_files = json_pointer(adverse_report, &["source", "files"])?
            .as_array()
            .ok_or("adverse source files must be an array")?;
        let adverse_file = source_files.first().ok_or("adverse source file missing")?;
        require_eq(
            json_pointer(adverse_file, &["source_rows"])?,
            &serde_json::json!([2]),
            "adverse source rows",
        )?;

        let mut missing_product: serde_json::Value = serde_json::from_str(&accepted_json)?;
        json_key_mut(
            &mut missing_product,
            &["compute_finance_attribution", "keys"],
            0,
        )?
        .as_object_mut()
        .ok_or("accepted compute key missing")?
        .remove("product");
        if decode_assessment_json(&missing_product.to_string()).is_ok() {
            return Err("removing 'product' must be rejected".into());
        }

        let mut empty_publication: serde_json::Value = serde_json::from_str(&accepted_json)?;
        *json_pointer_mut(&mut empty_publication, &["compute_finance_attribution"])? = serde_json::json!({
            "state": "unknown",
            "evidence": {
                "observed_lines": 0,
                "matched_lines": 0,
                "unresolved_lines": 0
            },
            "graph_coverage": "complete",
            "complete_attribution": null,
            "keys": [],
            "totals": [],
            "source": {
                "kind": "reconciled",
                "status": "provisional_unverified",
                "qualification": "validated_cur_rows_without_authenticated_source",
                "graph_coverage": "complete",
                "provisional": true,
                "files": [{
                    "checksum": vec![0; 32],
                    "source_rows": []
                }]
            }
        });
        let mut generic_empty_publication = empty_publication.clone();
        let generic_root = generic_empty_publication
            .as_object_mut()
            .ok_or("publication root must be an object")?;
        let empty_report = generic_root
            .remove("compute_finance_attribution")
            .ok_or("empty compute report missing")?;
        generic_root.insert("finance_attribution".to_owned(), empty_report);
        decode_assessment_json(&generic_empty_publication.to_string())?;
        if decode_assessment_json(&empty_publication.to_string()).is_ok() {
            return Err("zero-line reconciled compute publication must be rejected".into());
        }

        assert_compute_mutation_rejected(&accepted_json, |publication| {
            let key = json_key_mut(publication, &["compute_finance_attribution", "keys"], 0)?;
            *json_pointer_mut(key, &["service"])? = serde_json::json!("Amazon SageMaker");
            *json_pointer_mut(key, &["usage"])? = serde_json::json!("ml.p3.2xlarge");
            Ok(())
        })?;
        assert_compute_mutation_rejected(&adverse_json, |publication| {
            let key = json_key_mut(publication, &["compute_finance_attribution", "keys"], 0)?;
            *json_pointer_mut(key, &["product"])? = serde_json::json!("ec2_gpu");
            Ok(())
        })?;
        assert_compute_mutation_rejected(&adverse_json, |publication| {
            let key = json_key_mut(publication, &["compute_finance_attribution", "keys"], 0)?;
            *json_pointer_mut(key, &["usage"])? = serde_json::json!("BoxUsage:p3.2xlarge");
            Ok(())
        })?;
        assert_compute_mutation_rejected(&accepted_json, |publication| {
            let key = json_key_mut(publication, &["compute_finance_attribution", "keys"], 0)?;
            *json_pointer_mut(key, &["matched_scaled_units"])? = serde_json::json!("9999999999");
            *json_pointer_mut(key, &["unresolved_scaled_units"])? = serde_json::json!("1");
            Ok(())
        })?;
        assert_compute_mutation_rejected(&accepted_json, |publication| {
            let key = json_key_mut(publication, &["compute_finance_attribution", "keys"], 0)?;
            *json_pointer_mut(key, &["observed_scaled_units"])? = serde_json::json!("9999999999");
            *json_pointer_mut(key, &["matched_scaled_units"])? = serde_json::json!("9999999999");
            *json_pointer_mut(key, &["unresolved_scaled_units"])? = serde_json::json!("0");
            Ok(())
        })?;
        assert_compute_mutation_rejected(&accepted_json, |publication| {
            let total = json_key_mut(publication, &["compute_finance_attribution", "totals"], 0)?;
            *json_pointer_mut(total, &["observed_scaled_units"])? = serde_json::json!("9999999999");
            *json_pointer_mut(total, &["matched_scaled_units"])? = serde_json::json!("9999999999");
            *json_pointer_mut(total, &["unresolved_scaled_units"])? = serde_json::json!("0");
            Ok(())
        })?;
        assert_compute_mutation_rejected(&adverse_json, |publication| {
            let key = json_key_mut(publication, &["compute_finance_attribution", "keys"], 0)?;
            *json_pointer_mut(key, &["matched_scaled_units"])? = serde_json::json!("1");
            *json_pointer_mut(key, &["unresolved_scaled_units"])? =
                serde_json::json!("49999999999");
            Ok(())
        })?;
        assert_compute_mutation_rejected(&adverse_json, |publication| {
            let report = json_pointer_mut(publication, &["compute_finance_attribution"])?;
            *json_pointer_mut(report, &["state"])? = serde_json::json!("complete");
            *json_pointer_mut(report, &["complete_attribution"])? = serde_json::json!(true);
            *json_pointer_mut(report, &["evidence", "matched_lines"])? = serde_json::json!(1);
            *json_pointer_mut(report, &["evidence", "unresolved_lines"])? = serde_json::json!(0);
            let key = json_key_mut(report, &["keys"], 0)?;
            *json_pointer_mut(key, &["state"])? = serde_json::json!("complete");
            *json_pointer_mut(key, &["matched_lines"])? = serde_json::json!(1);
            *json_pointer_mut(key, &["unresolved_lines"])? = serde_json::json!(0);
            Ok(())
        })?;

        let sagemaker = [cur2_row(3, "ml.p3.2xlarge", None, "2.0000000000")];
        let sagemaker_spend =
            aggregate_reconciled_gpu_sagemaker("gpu-sagemaker", &sagemaker, catalog, graph, index)?;
        let sagemaker_total = sagemaker_spend
            .totals()
            .first()
            .ok_or("sagemaker compute report must have one total")?;
        require_eq(
            sagemaker_total.product(),
            ComputeProduct::SageMakerGpu,
            "SageMaker compute product",
        )?;
        let mut sagemaker_builder = ViewBuilder::new();
        sagemaker_builder.publish_compute_finance_attribution(&sagemaker_spend)?;
        let sagemaker_json = encode_assessment_json(&sagemaker_builder.finish())?;

        let mut recovery = AssessmentJsonPublication::new();
        require_eq(
            json_compute_product(
                recovery
                    .republish(&accepted_json)?
                    .compute_finance_attribution()
                    .ok_or("accepted compute report missing")?,
            )?,
            "ec2_gpu",
            "accepted recovery product",
        )?;
        require_eq(
            json_compute_product(
                recovery
                    .republish(&adverse_json)?
                    .compute_finance_attribution()
                    .ok_or("adverse compute report missing")?,
            )?,
            "unclassified",
            "adverse recovery product",
        )?;
        require_eq(
            json_compute_product(
                recovery
                    .republish(&accepted_json)?
                    .compute_finance_attribution()
                    .ok_or("recovered compute report missing")?,
            )?,
            "ec2_gpu",
            "second accepted recovery product",
        )?;
        if recovery.republish(&empty_publication.to_string()).is_ok() {
            return Err("zero-line reconciled report must be rejected on republish".into());
        }
        require(
            recovery.published().is_none(),
            "rejected zero-line report must not replace the typed publication",
        )?;
        require(
            recovery.published_json().is_none(),
            "rejected zero-line report must not replace the canonical publication",
        )?;
        require_eq(
            json_compute_product(
                recovery
                    .republish(&accepted_json)?
                    .compute_finance_attribution()
                    .ok_or("zero-line recovery compute report missing")?,
            )?,
            "ec2_gpu",
            "zero-line rejection recovery product",
        )?;
        let mut invalid_product: serde_json::Value = serde_json::from_str(&accepted_json)?;
        let invalid_key = json_key_mut(
            &mut invalid_product,
            &["compute_finance_attribution", "keys"],
            0,
        )?;
        *json_pointer_mut(invalid_key, &["product"])? = serde_json::json!("sagemaker_gpu");
        if recovery.republish(&invalid_product.to_string()).is_ok() {
            return Err("invalid product must be rejected on republish".into());
        }
        require(
            recovery.published().is_none(),
            "failed recovery must clear the typed publication",
        )?;
        require(
            recovery.published_json().is_none(),
            "failed recovery must clear the canonical publication",
        )?;
        let recovered = recovery
            .republish(&sagemaker_json)?
            .compute_finance_attribution()
            .ok_or("SageMaker compute report missing")?;
        let recovered_keys = json_pointer(recovered, &["keys"])?
            .as_array()
            .ok_or("recovered compute keys must be an array")?;
        let recovered_key = recovered_keys
            .first()
            .ok_or("recovered compute key missing")?;
        require_eq(
            json_str(recovered_key, &["service"])?,
            "Amazon SageMaker",
            "recovered key service",
        )?;
        require_eq(
            json_str(recovered_key, &["product"])?,
            "sagemaker_gpu",
            "recovered key product",
        )?;
        Ok(())
    })
}
