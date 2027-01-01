#![allow(
    warnings,
    clippy::all,
    clippy::panic_in_result_fn,
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::as_conversions,
    clippy::string_slice,
    clippy::panic,
    clippy::let_underscore_must_use,
    reason = "integration tests are checked for behavior, not production lint policy"
)]

use inventory_assessment::evidence::fact::{
    AmountBasis, CoverageClass, DedupOutcome, EvidenceReference, FindingLog, ReasonCode,
};
use inventory_assessment::waste::ws306::{
    CheckId, Classification, ConsumerClosure, DuplicateReplicaEvidence, EconomicEffect, Evidence,
    NotAssessedReason, ObjectVersionIdentity, Observation, RetentionStatus,
    TemporaryExportEvidence, assess_observation,
};
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};

fn resource(kind: &str) -> Result<ResourceKey, Box<dyn std::error::Error>> {
    resource_with_id(kind, "bucket/export/key")
}

fn resource_with_id(kind: &str, id: &str) -> Result<ResourceKey, Box<dyn std::error::Error>> {
    Ok(ResourceKey {
        account: AccountId::parse("123456789012")?,
        region: Region::parse("us-east-1")?,
        kind: Kind::parse(kind)?,
        id: ResourceId::parse(id)?,
    })
}

fn reference(byte: u8) -> EvidenceReference {
    EvidenceReference::from_bytes([byte; 32])
}

fn replica() -> ObjectVersionIdentity<'static> {
    ObjectVersionIdentity {
        bucket: b"bucket",
        key: b"object",
        version_id: b"v1",
    }
}

fn duplicate() -> Evidence<'static> {
    Evidence::DuplicateReplica(DuplicateReplicaEvidence {
        first: Some(replica()),
        second: Some(replica()),
        first_recovery_domain: Some(b"region-a"),
        second_recovery_domain: Some(b"region-a"),
        owner_confirmed: Some(true),
        required_distinct_dr_region: Some(false),
        duplicate_gb_month: Some(1),
        inventory_complete: true,
    })
}

fn expired_export() -> Evidence<'static> {
    Evidence::TemporaryExport(TemporaryExportEvidence {
        prefix: Some(b"bucket/export/key"),
        owner_confirmed: Some(true),
        expires_at_ms: Some(0),
        consumer_closure: ConsumerClosure::CompleteNoConsumers,
        retention: RetentionStatus::Inactive,
        observation_complete: true,
    })
}

#[test]
fn duplicate_replica_is_check_bound_and_never_claims_savings()
-> Result<(), Box<dyn std::error::Error>> {
    let resource = resource("AWS::S3::Object")?;
    let mut log = FindingLog::new();
    let observation = Observation {
        resource: &resource,
        check: CheckId::DuplicateReplicaTierPremium,
        evidence: duplicate(),
        evidence_reference: reference(1),
        period: 202612,
        observed_at_ms: 1,
    };
    let first = assess_observation(&mut log, observation)?;
    assert_eq!(first.classification, Classification::Finding);
    assert_eq!(first.economic_effect, EconomicEffect::Unpriced);
    assert_eq!(first.finding, Some(DedupOutcome::Added));
    assert_eq!(
        log.entries()[0].subject_key(),
        resource.id.as_str().as_bytes()
    );
    assert_eq!(
        log.entries()[0].rule_id(),
        b"s3.duplicate_replica_tier_premium"
    );
    assert_eq!(
        log.entries()[0].envelope().amount_basis(),
        AmountBasis::Uncertain { usd_micros: 0 }
    );

    let second = assess_observation(&mut log, observation)?;
    assert_eq!(second.classification, Classification::Finding);
    assert!(matches!(
        second.finding,
        Some(DedupOutcome::Duplicate { .. })
    ));
    assert_eq!(log.len(), 1);
    Ok(())
}

#[test]
fn required_dr_replica_is_near_miss_but_missing_identity_or_owner_is_not_assessed()
-> Result<(), Box<dyn std::error::Error>> {
    let resource = resource("AWS::S3::Object")?;
    let mut log = FindingLog::new();
    let required = match duplicate() {
        Evidence::DuplicateReplica(evidence) => {
            Evidence::DuplicateReplica(DuplicateReplicaEvidence {
                required_distinct_dr_region: Some(true),
                ..evidence
            })
        }
        Evidence::TemporaryExport(_) => return Err("unexpected evidence variant".into()),
    };
    let near_miss = assess_observation(
        &mut log,
        Observation {
            resource: &resource,
            check: CheckId::DuplicateReplicaTierPremium,
            evidence: required,
            evidence_reference: reference(2),
            period: 1,
            observed_at_ms: 2,
        },
    )?;
    assert_eq!(near_miss.classification, Classification::NoFinding);

    let missing_quantity = match duplicate() {
        Evidence::DuplicateReplica(evidence) => {
            Evidence::DuplicateReplica(DuplicateReplicaEvidence {
                duplicate_gb_month: None,
                ..evidence
            })
        }
        Evidence::TemporaryExport(_) => return Err("unexpected evidence variant".into()),
    };
    assert_eq!(
        assess_observation(
            &mut log,
            Observation {
                resource: &resource,
                check: CheckId::DuplicateReplicaTierPremium,
                evidence: missing_quantity,
                evidence_reference: reference(18),
                period: 18,
                observed_at_ms: 18,
            }
        )?
        .classification,
        Classification::NotAssessed(NotAssessedReason::MissingDuplicateQuantity)
    );

    let owner_rejects = match duplicate() {
        Evidence::DuplicateReplica(evidence) => {
            Evidence::DuplicateReplica(DuplicateReplicaEvidence {
                owner_confirmed: Some(false),
                ..evidence
            })
        }
        Evidence::TemporaryExport(_) => return Err("unexpected evidence variant".into()),
    };
    assert_eq!(
        assess_observation(
            &mut log,
            Observation {
                resource: &resource,
                check: CheckId::DuplicateReplicaTierPremium,
                evidence: owner_rejects,
                evidence_reference: reference(13),
                period: 13,
                observed_at_ms: 13,
            }
        )?
        .classification,
        Classification::NoFinding
    );

    let incomplete = match duplicate() {
        Evidence::DuplicateReplica(evidence) => {
            Evidence::DuplicateReplica(DuplicateReplicaEvidence {
                inventory_complete: false,
                ..evidence
            })
        }
        Evidence::TemporaryExport(_) => return Err("unexpected evidence variant".into()),
    };
    assert_eq!(
        assess_observation(
            &mut log,
            Observation {
                resource: &resource,
                check: CheckId::DuplicateReplicaTierPremium,
                evidence: incomplete,
                evidence_reference: reference(14),
                period: 14,
                observed_at_ms: 14,
            }
        )?
        .classification,
        Classification::NotAssessed(NotAssessedReason::IncompleteEvidence)
    );

    let zero_quantity = match duplicate() {
        Evidence::DuplicateReplica(evidence) => {
            Evidence::DuplicateReplica(DuplicateReplicaEvidence {
                duplicate_gb_month: Some(0),
                ..evidence
            })
        }
        Evidence::TemporaryExport(_) => return Err("unexpected evidence variant".into()),
    };
    assert_eq!(
        assess_observation(
            &mut log,
            Observation {
                resource: &resource,
                check: CheckId::DuplicateReplicaTierPremium,
                evidence: zero_quantity,
                evidence_reference: reference(12),
                period: 12,
                observed_at_ms: 12,
            }
        )?
        .classification,
        Classification::NoFinding
    );

    let distinct_domain = match duplicate() {
        Evidence::DuplicateReplica(evidence) => {
            Evidence::DuplicateReplica(DuplicateReplicaEvidence {
                second_recovery_domain: Some(b"region-b"),
                ..evidence
            })
        }
        Evidence::TemporaryExport(_) => return Err("unexpected evidence variant".into()),
    };
    assert_eq!(
        assess_observation(
            &mut log,
            Observation {
                resource: &resource,
                check: CheckId::DuplicateReplicaTierPremium,
                evidence: distinct_domain,
                evidence_reference: reference(11),
                period: 11,
                observed_at_ms: 11,
            }
        )?
        .classification,
        Classification::NoFinding
    );

    let missing_identity = match duplicate() {
        Evidence::DuplicateReplica(evidence) => {
            Evidence::DuplicateReplica(DuplicateReplicaEvidence {
                second: None,
                ..evidence
            })
        }
        Evidence::TemporaryExport(_) => return Err("unexpected evidence variant".into()),
    };
    let inner_missing_identity = assess_observation(
        &mut log,
        Observation {
            resource: &resource,
            check: CheckId::DuplicateReplicaTierPremium,
            evidence: missing_identity,
            evidence_reference: reference(3),
            period: 2,
            observed_at_ms: 3,
        },
    )?;
    assert_eq!(
        inner_missing_identity.classification,
        Classification::NotAssessed(NotAssessedReason::MissingReplicaIdentity)
    );

    let missing_owner = match duplicate() {
        Evidence::DuplicateReplica(evidence) => {
            Evidence::DuplicateReplica(DuplicateReplicaEvidence {
                owner_confirmed: None,
                ..evidence
            })
        }
        Evidence::TemporaryExport(_) => return Err("unexpected evidence variant".into()),
    };
    assert_eq!(
        assess_observation(
            &mut log,
            Observation {
                resource: &resource,
                check: CheckId::DuplicateReplicaTierPremium,
                evidence: missing_owner,
                evidence_reference: reference(4),
                period: 3,
                observed_at_ms: 4,
            }
        )?
        .classification,
        Classification::NotAssessed(NotAssessedReason::MissingOwnerConfirmation)
    );
    Ok(())
}

#[test]
fn export_requires_expiry_owner_consumer_closure_and_no_retention()
-> Result<(), Box<dyn std::error::Error>> {
    let resource = resource("AWS::S3::ObjectPrefix")?;
    let mut log = FindingLog::new();
    let finding = assess_observation(
        &mut log,
        Observation {
            resource: &resource,
            check: CheckId::TemporaryExportExpiry,
            evidence: expired_export(),
            evidence_reference: reference(5),
            period: 1,
            observed_at_ms: 31 * 24 * 60 * 60 * 1000,
        },
    )?;
    assert_eq!(finding.classification, Classification::Finding);
    assert_eq!(finding.economic_effect, EconomicEffect::HygieneOnly);
    assert_eq!(finding.finding, Some(DedupOutcome::Added));
    let export_finding = log
        .entries()
        .iter()
        .find(|entry| entry.rule_id() == b"s3.temporary_export_expiry")
        .ok_or("temporary export observation was not recorded")?;
    assert_eq!(
        export_finding.envelope().amount_basis(),
        AmountBasis::Uncertain { usd_micros: 0 }
    );

    let future = match expired_export() {
        Evidence::TemporaryExport(evidence) => Evidence::TemporaryExport(TemporaryExportEvidence {
            expires_at_ms: Some(31 * 24 * 60 * 60 * 1000 - 1),
            ..evidence
        }),
        Evidence::DuplicateReplica(_) => return Err("unexpected evidence variant".into()),
    };
    assert_eq!(
        assess_observation(
            &mut log,
            Observation {
                resource: &resource,
                check: CheckId::TemporaryExportExpiry,
                evidence: future,
                evidence_reference: reference(6),
                period: 2,
                observed_at_ms: 31 * 24 * 60 * 60 * 1000,
            }
        )?
        .classification,
        Classification::NoFinding
    );

    let near_miss = match expired_export() {
        Evidence::TemporaryExport(evidence) => Evidence::TemporaryExport(TemporaryExportEvidence {
            expires_at_ms: Some(1),
            ..evidence
        }),
        Evidence::DuplicateReplica(_) => return Err("unexpected evidence variant".into()),
    };
    assert_eq!(
        assess_observation(
            &mut log,
            Observation {
                resource: &resource,
                check: CheckId::TemporaryExportExpiry,
                evidence: near_miss,
                evidence_reference: reference(15),
                period: 15,
                observed_at_ms: 31 * 24 * 60 * 60 * 1000,
            }
        )?
        .classification,
        Classification::NoFinding
    );
    assert!(
        log.entries()
            .iter()
            .any(|entry| entry.rule_id() == b"s3.temporary_export_expiry")
    );
    let exact_boundary = assess_observation(
        &mut log,
        Observation {
            resource: &resource,
            check: CheckId::TemporaryExportExpiry,
            evidence: expired_export(),
            evidence_reference: reference(19),
            period: 19,
            observed_at_ms: 31 * 24 * 60 * 60 * 1000,
        },
    )?;
    assert_eq!(exact_boundary.classification, Classification::Finding);

    let owner_rejects = match expired_export() {
        Evidence::TemporaryExport(evidence) => Evidence::TemporaryExport(TemporaryExportEvidence {
            owner_confirmed: Some(false),
            ..evidence
        }),
        Evidence::DuplicateReplica(_) => return Err("unexpected evidence variant".into()),
    };
    assert_eq!(
        assess_observation(
            &mut log,
            Observation {
                resource: &resource,
                check: CheckId::TemporaryExportExpiry,
                evidence: owner_rejects,
                evidence_reference: reference(16),
                period: 16,
                observed_at_ms: 31 * 24 * 60 * 60 * 1000,
            }
        )?
        .classification,
        Classification::NoFinding
    );

    let incomplete_inventory = match expired_export() {
        Evidence::TemporaryExport(evidence) => Evidence::TemporaryExport(TemporaryExportEvidence {
            observation_complete: false,
            ..evidence
        }),
        Evidence::DuplicateReplica(_) => return Err("unexpected evidence variant".into()),
    };
    assert_eq!(
        assess_observation(
            &mut log,
            Observation {
                resource: &resource,
                check: CheckId::TemporaryExportExpiry,
                evidence: incomplete_inventory,
                evidence_reference: reference(17),
                period: 17,
                observed_at_ms: 31 * 24 * 60 * 60 * 1000,
            }
        )?
        .classification,
        Classification::NotAssessed(NotAssessedReason::IncompleteEvidence)
    );

    let incomplete = match expired_export() {
        Evidence::TemporaryExport(evidence) => Evidence::TemporaryExport(TemporaryExportEvidence {
            consumer_closure: ConsumerClosure::Incomplete,
            ..evidence
        }),
        Evidence::DuplicateReplica(_) => return Err("unexpected evidence variant".into()),
    };
    assert_eq!(
        assess_observation(
            &mut log,
            Observation {
                resource: &resource,
                check: CheckId::TemporaryExportExpiry,
                evidence: incomplete,
                evidence_reference: reference(7),
                period: 3,
                observed_at_ms: 3,
            }
        )?
        .classification,
        Classification::NotAssessed(NotAssessedReason::MissingConsumerClosure)
    );

    let active = match expired_export() {
        Evidence::TemporaryExport(evidence) => Evidence::TemporaryExport(TemporaryExportEvidence {
            consumer_closure: ConsumerClosure::CompleteWithConsumers,
            ..evidence
        }),
        Evidence::DuplicateReplica(_) => return Err("unexpected evidence variant".into()),
    };
    assert_eq!(
        assess_observation(
            &mut log,
            Observation {
                resource: &resource,
                check: CheckId::TemporaryExportExpiry,
                evidence: active,
                evidence_reference: reference(8),
                period: 4,
                observed_at_ms: 4,
            }
        )?
        .classification,
        Classification::NoFinding
    );

    let retention = match expired_export() {
        Evidence::TemporaryExport(evidence) => Evidence::TemporaryExport(TemporaryExportEvidence {
            retention: RetentionStatus::Active,
            ..evidence
        }),
        Evidence::DuplicateReplica(_) => return Err("unexpected evidence variant".into()),
    };
    assert_eq!(
        assess_observation(
            &mut log,
            Observation {
                resource: &resource,
                check: CheckId::TemporaryExportExpiry,
                evidence: retention,
                evidence_reference: reference(9),
                period: 5,
                observed_at_ms: 5,
            }
        )?
        .classification,
        Classification::NoFinding
    );
    Ok(())
}

#[test]
fn future_expiry_is_not_a_finding_at_the_public_boundary() -> Result<(), Box<dyn std::error::Error>>
{
    let resource = resource("AWS::S3::ObjectPrefix")?;
    let mut log = FindingLog::new();
    let evidence = match expired_export() {
        Evidence::TemporaryExport(evidence) => Evidence::TemporaryExport(TemporaryExportEvidence {
            expires_at_ms: Some(u64::MAX),
            ..evidence
        }),
        Evidence::DuplicateReplica(_) => return Err("unexpected evidence variant".into()),
    };
    let result = assess_observation(
        &mut log,
        Observation {
            resource: &resource,
            check: CheckId::TemporaryExportExpiry,
            evidence,
            evidence_reference: reference(22),
            period: 22,
            observed_at_ms: 0,
        },
    )?;
    assert_eq!(result.classification, Classification::NoFinding);
    assert_eq!(result.economic_effect, EconomicEffect::HygieneOnly);
    assert_eq!(result.finding, Some(DedupOutcome::Added));
    Ok(())
}

#[test]
fn missing_export_evidence_is_unassessed_at_the_public_boundary()
-> Result<(), Box<dyn std::error::Error>> {
    let valid_resource = resource("AWS::S3::ObjectPrefix")?;
    let mut log = FindingLog::new();
    let valid = assess_observation(
        &mut log,
        Observation {
            resource: &valid_resource,
            check: CheckId::TemporaryExportExpiry,
            evidence: expired_export(),
            evidence_reference: reference(20),
            period: 20,
            observed_at_ms: 31 * 24 * 60 * 60 * 1000,
        },
    )?;
    assert_eq!(valid.classification, Classification::Finding);
    assert_eq!(valid.economic_effect, EconomicEffect::HygieneOnly);
    assert_eq!(log.len(), 1);

    let cases = [
        (
            "bucket/export/missing-owner",
            TemporaryExportEvidence {
                owner_confirmed: None,
                ..match expired_export() {
                    Evidence::TemporaryExport(evidence) => evidence,
                    Evidence::DuplicateReplica(_) => {
                        return Err("unexpected evidence variant".into());
                    }
                }
            },
            NotAssessedReason::MissingOwnerConfirmation,
        ),
        (
            "bucket/export/missing-expiry",
            TemporaryExportEvidence {
                expires_at_ms: None,
                ..match expired_export() {
                    Evidence::TemporaryExport(evidence) => evidence,
                    Evidence::DuplicateReplica(_) => {
                        return Err("unexpected evidence variant".into());
                    }
                }
            },
            NotAssessedReason::MissingExportExpiry,
        ),
        (
            "bucket/export/unknown-retention",
            TemporaryExportEvidence {
                retention: RetentionStatus::Unknown,
                ..match expired_export() {
                    Evidence::TemporaryExport(evidence) => evidence,
                    Evidence::DuplicateReplica(_) => {
                        return Err("unexpected evidence variant".into());
                    }
                }
            },
            NotAssessedReason::MissingRetentionStatus,
        ),
        (
            "bucket/export/incomplete-closure",
            TemporaryExportEvidence {
                consumer_closure: ConsumerClosure::Incomplete,
                ..match expired_export() {
                    Evidence::TemporaryExport(evidence) => evidence,
                    Evidence::DuplicateReplica(_) => {
                        return Err("unexpected evidence variant".into());
                    }
                }
            },
            NotAssessedReason::MissingConsumerClosure,
        ),
        (
            "bucket/export/no-prefix",
            TemporaryExportEvidence {
                prefix: None,
                ..match expired_export() {
                    Evidence::TemporaryExport(evidence) => evidence,
                    Evidence::DuplicateReplica(_) => {
                        return Err("unexpected evidence variant".into());
                    }
                }
            },
            NotAssessedReason::MissingExportPrefix,
        ),
        (
            "bucket/export/prefix-mismatch",
            TemporaryExportEvidence {
                prefix: Some(b"bucket/export/different-key"),
                ..match expired_export() {
                    Evidence::TemporaryExport(evidence) => evidence,
                    Evidence::DuplicateReplica(_) => {
                        return Err("unexpected evidence variant".into());
                    }
                }
            },
            NotAssessedReason::MissingExportPrefix,
        ),
    ];

    for (id, evidence, reason) in cases {
        let resource = resource_with_id("AWS::S3::ObjectPrefix", id)?;
        let inner_evidence = if reason == NotAssessedReason::MissingExportPrefix {
            evidence
        } else {
            TemporaryExportEvidence {
                prefix: Some(id.as_bytes()),
                ..evidence
            }
        };
        let result = assess_observation(
            &mut log,
            Observation {
                resource: &resource,
                check: CheckId::TemporaryExportExpiry,
                evidence: Evidence::TemporaryExport(inner_evidence),
                evidence_reference: reference(21),
                period: 21,
                observed_at_ms: 31 * 24 * 60 * 60 * 1000,
            },
        )?;
        assert_eq!(result.classification, Classification::NotAssessed(reason));
        assert_eq!(result.economic_effect, EconomicEffect::HygieneOnly);
        assert_eq!(result.finding, Some(DedupOutcome::Added));

        let finding = log
            .entries()
            .iter()
            .find(|entry| entry.subject_key() == id.as_bytes())
            .ok_or("missing-evidence result was not recorded")?;
        assert_eq!(
            finding.envelope().coverage_class(),
            CoverageClass::NoCoverage
        );
        assert_eq!(finding.envelope().reason_code(), ReasonCode::FieldAbsent);
        assert_eq!(finding.envelope().amount_basis(), AmountBasis::Absent);
    }

    assert_eq!(log.len(), 7);
    assert_eq!(
        log.entries()[0].envelope().coverage_class(),
        CoverageClass::Fresh
    );
    assert_eq!(
        log.entries()[0].envelope().amount_basis(),
        AmountBasis::Uncertain { usd_micros: 0 }
    );
    Ok(())
}

#[test]
fn contract_ids_and_threshold_are_exact() {
    assert_eq!(
        CheckId::DuplicateReplicaTierPremium.as_str(),
        "s3.duplicate_replica_tier_premium"
    );
    assert_eq!(
        CheckId::TemporaryExportExpiry.as_str(),
        "s3.temporary_export_expiry"
    );
    assert_eq!(CheckId::ALL.len(), 2);
    assert_eq!(
        inventory_assessment::waste::ws306::POLICIES[0].threshold,
        "duplicate GB-month > 0"
    );
    assert_eq!(
        inventory_assessment::waste::ws306::POLICIES[1].threshold,
        "now - expires_at >= 31 days"
    );
}

#[test]
fn mismatched_check_and_evidence_is_not_eligible() -> Result<(), Box<dyn std::error::Error>> {
    let resource = resource("AWS::S3::Object")?;
    let mut log = FindingLog::new();
    let result = assess_observation(
        &mut log,
        Observation {
            resource: &resource,
            check: CheckId::TemporaryExportExpiry,
            evidence: duplicate(),
            evidence_reference: reference(10),
            period: 1,
            observed_at_ms: 1,
        },
    )?;
    assert_eq!(result.classification, Classification::NotEligible);
    assert_eq!(result.finding, None);
    assert_eq!(log.len(), 0);
    Ok(())
}
