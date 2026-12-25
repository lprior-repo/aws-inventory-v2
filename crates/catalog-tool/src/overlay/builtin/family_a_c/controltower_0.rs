use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        reviewed_missing_binding(
            "CreateLandingZone",
            &["version"],
            "Creates a new landing zone. This API call starts an asynchronous operation that creates and configures a landing zone, based on the parameters specified in the manifest JSON file.",
        ),
        reviewed_missing_binding(
            "DeleteLandingZone",
            &["landingZoneIdentifier"],
            "Decommissions a landing zone. This API call starts an asynchronous operation that deletes Amazon Web Services Control Tower resources deployed in accounts managed by Amazon Web Services Control Tower. Decommissioning a landing…",
        ),
        reviewed_missing_binding(
            "DisableBaseline",
            &["enabledBaselineIdentifier"],
            "Disable an EnabledBaseline resource on the specified Target. This API starts an asynchronous operation to remove all resources deployed as part of the baseline enablement. The resource will vary depending on the enabled baseline.…",
        ),
        (
            "DisableControl",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is operationIdentifier; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: This API call turns off a control. It starts an asynchronous operation that deletes Amazon Web Services resources on the specified organizational unit and the accounts it contains. The resources will vary according to the control…",
            ),
        ),
        reviewed_missing_binding(
            "EnableBaseline",
            &["baselineVersion", "baselineIdentifier", "targetIdentifier"],
            "Enable (apply) a Baseline to a Target. This API starts an asynchronous operation to deploy resources specified by the Baseline to the specified Target. For usage examples, see the Amazon Web Services Control Tower User Guide .",
        ),
        reviewed_missing_binding(
            "EnableControl",
            &["controlIdentifier", "targetIdentifier"],
            "This API call activates a control. It starts an asynchronous operation that creates Amazon Web Services resources on the specified organizational unit and the accounts it contains. The resources created will vary according to the…",
        ),
        reviewed_missing_binding(
            "GetBaseline",
            &["baselineIdentifier"],
            "Retrieve details about an existing Baseline resource by specifying its identifier. For usage examples, see the Amazon Web Services Control Tower User Guide .",
        ),
        reviewed_missing_binding(
            "GetBaselineOperation",
            &["operationIdentifier"],
            "Returns the details of an asynchronous baseline operation, as initiated by any of these APIs: EnableBaseline , DisableBaseline , UpdateEnabledBaseline , ResetEnabledBaseline . A status message is displayed in case of operation…",
        ),
        reviewed_missing_binding(
            "GetControlOperation",
            &["operationIdentifier"],
            "Returns the status of a particular EnableControl or DisableControl operation. Displays a message in case of error. Details for an operation are available for 90 days. For usage examples, see the Controls Reference Guide .",
        ),
        reviewed_missing_binding(
            "GetEnabledBaseline",
            &["enabledBaselineIdentifier"],
            "Retrieve details of an EnabledBaseline resource by specifying its identifier.",
        ),
        reviewed_missing_binding(
            "GetEnabledControl",
            &["enabledControlIdentifier"],
            "Retrieves details about an enabled control. For usage examples, see the Controls Reference Guide .",
        ),
        reviewed_missing_binding(
            "GetLandingZone",
            &["landingZoneIdentifier"],
            "Returns details about the landing zone. Displays a message in case of error.",
        ),
        reviewed_missing_binding(
            "GetLandingZoneOperation",
            &["operationIdentifier"],
            "Returns the status of the specified landing zone operation. Details for an operation are available for 90 days.",
        ),
        (
            "ListBaselines",
            deferred(
                "No safe resource collection plan is approved for this modeled operation. Its output is baselines; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: Returns a summary list of all available baselines. For usage examples, see the Amazon Web Services Control Tower User Guide .",
            ),
        ),
        (
            "ListControlOperations",
            OperationOverlay {
                queryable: vec![path("operationIdentifier")?],
                ..read(
                    "controlOperations",
                    Identity::Key(vec![path("operationIdentifier")?]),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "ListEnabledBaselines",
            OperationOverlay {
                fixed: [(path("includeChildren")?, FixedValue::Boolean(true))]
                    .into_iter()
                    .collect(),
                queryable: vec![path("arn")?],
                ..super::regional_arn("enabledBaselines", "arn", Some(("nextToken", "nextToken")))?
            },
        ),
        (
            "ListEnabledControls",
            OperationOverlay {
                fixed: [(path("includeChildren")?, FixedValue::Boolean(true))]
                    .into_iter()
                    .collect(),
                queryable: vec![path("arn")?],
                ..super::regional_arn("enabledControls", "arn", Some(("nextToken", "nextToken")))?
            },
        ),
        (
            "ListLandingZoneOperations",
            OperationOverlay {
                queryable: vec![path("operationIdentifier")?],
                ..read(
                    "landingZoneOperations",
                    Identity::Key(vec![path("operationIdentifier")?]),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "ListLandingZones",
            OperationOverlay {
                queryable: vec![path("arn")?],
                ..super::regional_arn(
                    "landingZones",
                    "arn",
                    Some(("nextToken", "nextToken")),
                )?
            },
        ),
        reviewed_missing_binding(
            "ListTagsForResource",
            &["resourceArn"],
            "Returns a list of tags associated with the resource. For usage examples, see the Controls Reference Guide .",
        ),
        reviewed_missing_binding(
            "ResetEnabledBaseline",
            &["enabledBaselineIdentifier"],
            "Re-enables an EnabledBaseline resource. For example, this API can re-apply the existing Baseline after a new member account is moved to the target OU. For usage examples, see the Amazon Web Services Control Tower User Guide .",
        ),
        reviewed_missing_binding(
            "ResetEnabledControl",
            &["enabledControlIdentifier"],
            "Resets an enabled control. Does not work for controls implemented with SCPs.",
        ),
        reviewed_missing_binding(
            "ResetLandingZone",
            &["landingZoneIdentifier"],
            "This API call resets a landing zone. It starts an asynchronous operation that resets the landing zone to the parameters specified in the original configuration, which you specified in the manifest file. Nothing in the manifest…",
        ),
        reviewed_missing_binding(
            "TagResource",
            &["resourceArn", "tags"],
            "Applies tags to a resource. For usage examples, see the Controls Reference Guide .",
        ),
        reviewed_missing_binding(
            "UntagResource",
            &["resourceArn", "tagKeys"],
            "Removes tags from a resource. For usage examples, see the Controls Reference Guide .",
        ),
    ])
}

pub(super) fn part_1() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        reviewed_missing_binding(
            "UpdateEnabledBaseline",
            &["baselineVersion", "enabledBaselineIdentifier"],
            "Updates an EnabledBaseline resource's applied parameters or version. For usage examples, see the Amazon Web Services Control Tower User Guide .",
        ),
        reviewed_missing_binding(
            "UpdateEnabledControl",
            &["parameters", "enabledControlIdentifier"],
            "Updates the configuration of an already enabled control. If the enabled control shows an EnablementStatus of SUCCEEDED, supply parameters that are different from the currently configured parameters. Otherwise, Amazon Web Services…",
        ),
        reviewed_missing_binding(
            "UpdateLandingZone",
            &["version", "landingZoneIdentifier"],
            "This API call updates the landing zone. It starts an asynchronous operation that updates the landing zone based on the new landing zone version, or on the changed parameters specified in the updated manifest file.",
        ),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::overlay::{ItemSelector, MemberPath, Paginator, TokenPair};

    #[test]
    fn list_landing_zones_is_read_enumeration_not_mutating() -> Result<(), NameError> {
        let landing_zones = super::part_0()?
            .into_iter()
            .find(|(name, _)| *name == "ListLandingZones")
            .map(|(_, overlay)| overlay)
            .ok_or_else(|| NameError {
                value: "ListLandingZones absent from controltower part_0".to_owned(),
            })?;
        assert_eq!(landing_zones.class, Some(OverlayClass::Enumerate));
        assert_eq!(
            landing_zones.items,
            Some(ItemSelector::parse("landingZones")?)
        );
        assert_eq!(
            landing_zones.identity,
            Some(Identity::Arn(MemberPath::new("arn")?))
        );
        assert_eq!(
            landing_zones.paginator,
            Some(Paginator::Token(TokenPair::new(
                MemberPath::new("nextToken")?,
                MemberPath::new("nextToken")?,
            )))
        );
        assert_eq!(landing_zones.queryable, vec![MemberPath::new("arn")?]);
        assert_eq!(landing_zones.scope, Some(Scope::Region));
        assert!(landing_zones.fixed.is_empty());
        assert!(landing_zones.bind.is_empty());
        Ok(())
    }
}
