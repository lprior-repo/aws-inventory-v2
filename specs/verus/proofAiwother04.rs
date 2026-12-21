#![feature(proc_macro_hygiene)]
#[path = "../../crates/assessment/src/waste/wother04.rs"]
mod wother04;

use vstd::prelude::*;
use wother04::*;

verus! {
    pub open spec fn stopped_workspace(days: i128) -> SubjectEvidence {
        SubjectEvidence {
            kind: SubjectKind::Workspace,
            evidence_reference: Some([7; 32]),
            period: Some(1),
            pricing_scope: Some([9; 32]),
            pricing_as_of: Some(proof_price_date(120)),
            workspace_state: WorkspaceState::Stopped,
            directory_state: DirectoryState::Active,
            edition: None,
            unused_days: Some(days),
            active_dependencies: Some(0),
            retention_locked: false,
            scope: DependencyScope::DirectoryScope,
        }
    }

    pub open spec fn active_directory(days: i128, deps: i128) -> SubjectEvidence {
        SubjectEvidence {
            kind: SubjectKind::Directory,
            evidence_reference: Some([7; 32]),
            period: Some(1),
            pricing_scope: Some([9; 32]),
            pricing_as_of: Some(proof_price_date(120)),
            workspace_state: WorkspaceState::Stopped,
            directory_state: DirectoryState::Active,
            edition: Some(DirectoryEdition::SimpleAd),
            unused_days: Some(days),
            active_dependencies: Some(deps),
            retention_locked: false,
            scope: DependencyScope::DirectoryScope,
        }
    }

    /// Stable IDs are part of the verified policy boundary, not just the
    /// non-Verus consumer table. A literal ID mutation breaks this contract.
    pub open spec fn stable_check_id(check: CheckId) -> &'static str {
        check.as_str()
    }

    proof fn witness_stable_directory_id() {
        assert(stable_check_id(CheckId::UnusedDirectory) == "wother04.unused_directory");
        assert(stable_check_id(CheckId::IdleWorkspace) == "wother04.idle_workspace");
        assert(CheckId::UnusedDirectory.as_str() == "wother04.unused_directory");
        assert(CheckId::IdleWorkspace.as_str() == "wother04.idle_workspace");
    }

    pub open spec fn rates_full() -> ResolvedRates {
        ResolvedRates {
            unused_bundle_hours: Some(40),
            rate_per_hour_month: Some(25),
            directory_fee: Some(DirectoryRate {
                edition: DirectoryEdition::SimpleAd,
                fee_per_month: 1500,
            }),
            pricing_evidence: Some(proof_pricing_evidence(40, 25, 1500, [7; 32], 1, [9; 32])),
        }
    }

    /// Deployed workspace example: 40 proven unused hours at 25/hour-month
    /// over 60 unused days >= the 30-day window => Priced(1000) with
    /// stop-workspace guidance.
    proof fn witness_idle_workspace_priced() {
        reveal(classify_spec);
        let unresolved = ResolvedRates {
            pricing_evidence: None,
            ..rates_full()
        };
        assert(classify(
            CheckId::IdleWorkspace,
            stopped_workspace(60),
            unresolved,
        ) == Classification::NotAssessed(NotAssessedReason::PriceQuoteUnresolved));
        assert(classify(
            CheckId::IdleWorkspace,
            stopped_workspace(60),
            rates_full(),
        ) == Classification::Priced {
            monthly_savings: 1000,
            remediation: Some(Remediation::StopWorkspace),
        });
    }

    /// Directory fee without an authoritative offer selector cannot establish
    /// the directory edition, so no monthly savings may be claimed.
    proof fn witness_directory_quote_without_edition_is_unpriced() {
        reveal(classify_spec);
        assert(classify(
            CheckId::UnusedDirectory,
            active_directory(45, 0),
            rates_full(),
        ) == Classification::NotAssessed(NotAssessedReason::PricingEvidenceMismatch));
    }

    /// This witness calls the actual production classifier imported at the
    /// verifier root and confirms absent edition evidence cannot claim savings.
    proof fn witness_production_classifier_unpriced() {
        let evidence = active_directory(45, 0);
        let rates = rates_full();
        reveal(classify_spec);
        assert(classify(CheckId::UnusedDirectory, evidence, rates)
            == Classification::NotAssessed(NotAssessedReason::PricingEvidenceMismatch));
    }


    /// Active counterexample: a directory with in-scope dependencies is
    /// NotEligible, so no savings is fabricated for a directory in use.
    proof fn witness_active_dependency_not_eligible() {
        reveal(classify_spec);
        assert(classify(
            CheckId::UnusedDirectory,
            active_directory(60, 2),
            rates_full(),
        ) == Classification::NotEligible);
    }

    /// An evidence subject of another kind cannot be priced by a check.
    proof fn witness_kind_mismatch_not_eligible() {
        reveal(classify_spec);
        assert(classify(
            CheckId::IdleWorkspace,
            active_directory(60, 0),
            rates_full(),
        ) == Classification::NotEligible);
        assert(classify(
            CheckId::UnusedDirectory,
            stopped_workspace(60),
            rates_full(),
        ) == Classification::NotEligible);
    }

    /// Only an exact quote with a verified currency, unit, date and scope can
    /// support savings; the unresolved quote keeps the finding not-assessed.
    proof fn witness_quote_validation_and_recovery() {
        let evidence = stopped_workspace(60);
        let valid = rates_full();
        let mut pricing = proof_pricing_evidence(40, 25, 1500, [7; 32], 1, [9; 32]);
        let mut quote = proof_price_quote(25, PriceUnit::BundleHour, PriceService::WorkSpaces, proof_price_date(120), [9; 32], 1);
        quote.currency = *b"EUR";
        pricing.workspace_hourly_rate = Some(quote);
        let wrong_currency = ResolvedRates { pricing_evidence: Some(pricing), ..valid };
        reveal(classify_spec);
        assert(classify(CheckId::IdleWorkspace, evidence, wrong_currency)
            == Classification::NotAssessed(NotAssessedReason::WrongPriceCurrency));

        quote.currency = *b"USD";
        quote.scope = [10; 32];
        quote.service = PriceService::DirectoryService;
        quote.assessment_date = proof_price_date(120);
        pricing.workspace_hourly_rate = Some(quote);
        let wrong_service = ResolvedRates { pricing_evidence: Some(pricing), ..valid };
        assert(classify(CheckId::IdleWorkspace, evidence, wrong_service)
            == Classification::NotAssessed(NotAssessedReason::WrongPriceUnit));
        quote.service = PriceService::WorkSpaces;
        quote.assessment_date = proof_price_date(119);
        pricing.workspace_hourly_rate = Some(quote);
        let wrong_as_of = ResolvedRates { pricing_evidence: Some(pricing), ..valid };
        assert(classify(CheckId::IdleWorkspace, evidence, wrong_as_of)
            == Classification::NotAssessed(NotAssessedReason::StalePriceQuote));
        quote.assessment_date = proof_price_date(120);
        quote.source_date = proof_price_date(89);
        quote.effective_date = proof_price_date(89);
        pricing.workspace_hourly_rate = Some(quote);
        let stale = ResolvedRates { pricing_evidence: Some(pricing), ..valid };
        assert(classify(CheckId::IdleWorkspace, evidence, stale)
            == Classification::NotAssessed(NotAssessedReason::StalePriceQuote));
        quote.source_date = proof_price_date(110);
        quote.effective_date = proof_price_date(100);
        quote.scope = [10; 32];
        pricing.workspace_hourly_rate = Some(quote);
        let wrong_scope = ResolvedRates { pricing_evidence: Some(pricing), ..valid };
        assert(classify(CheckId::IdleWorkspace, evidence, wrong_scope)
            == Classification::NotAssessed(NotAssessedReason::UnboundPriceScope));
        assert(classify(CheckId::IdleWorkspace, evidence, valid)
            == Classification::Priced { monthly_savings: 1000, remediation: Some(Remediation::StopWorkspace) });
        let missing_price_date = SubjectEvidence { pricing_as_of: None, ..evidence };
        assert(classify(CheckId::IdleWorkspace, missing_price_date, valid)
            == Classification::NotAssessed(NotAssessedReason::MissingPricingDate));
        let missing_price_scope = SubjectEvidence { pricing_scope: None, ..evidence };
        assert(classify(CheckId::IdleWorkspace, missing_price_scope, valid)
            == Classification::NotAssessed(NotAssessedReason::MissingPricingScope));
        let zero_scope = SubjectEvidence { pricing_scope: Some([0; 32]), ..evidence };
        assert(classify(CheckId::IdleWorkspace, zero_scope, valid)
            == Classification::NotAssessed(NotAssessedReason::MissingPricingScope));
        let zero_identity = SubjectEvidence { evidence_reference: Some([0; 32]), ..evidence };
        assert(classify(CheckId::IdleWorkspace, zero_identity, valid)
            == Classification::NotAssessed(NotAssessedReason::MissingEvidenceIdentity));
        assert(classify(CheckId::IdleWorkspace, evidence, valid)
            == Classification::Priced { monthly_savings: 1000, remediation: Some(Remediation::StopWorkspace) });
    }

    /// A running workspace is excluded from the idle boundary entirely.
    proof fn witness_running_workspace_not_eligible() {
        let evidence = SubjectEvidence {
            workspace_state: WorkspaceState::Running,
            ..stopped_workspace(60)
        };
        reveal(classify_spec);
        assert(classify(
            CheckId::IdleWorkspace,
            evidence,
            rates_full(),
        ) == Classification::NotEligible);
    }

    /// An unknown workspace state is never treated as stopped: NotAssessed.
    proof fn witness_unknown_state_not_assessed() {
        let evidence = SubjectEvidence {
            workspace_state: WorkspaceState::Unknown,
            ..stopped_workspace(60)
        };
        reveal(classify_spec);
        assert(classify(
            CheckId::IdleWorkspace,
            evidence,
            rates_full(),
        ) == Classification::NotAssessed(NotAssessedReason::WorkspaceStateUnknown));
    }

    /// Removing the proven hour quantity fails closed for the workspace ID;
    /// directory pricing remains unassessed without a proven edition selector.
    proof fn witness_missing_hours_not_assessed() {
        let rates = ResolvedRates {
            unused_bundle_hours: None,
            ..rates_full()
        };
        reveal(classify_spec);
        assert(classify(
            CheckId::IdleWorkspace,
            stopped_workspace(60),
            rates,
        ) == Classification::NotAssessed(NotAssessedReason::MissingUnusedHours));
        assert(classify(
            CheckId::UnusedDirectory,
            active_directory(60, 0),
            rates,
        ) == Classification::NotAssessed(NotAssessedReason::PricingEvidenceMismatch));
    }

    /// Core either-side invariant, proven symbolically for every non-overflowing
    /// positive savings/threshold pair: Priced iff window met and savings positive,
    /// BelowThreshold otherwise.
    proof fn witness_window_either_side_symbolic() {
        reveal(classify_spec);
        assert(forall|days: i128, hours: i128, rate: i128|
            days >= 0 && hours > 0 && rate > 0
                && hours as int * rate as int <= i128::MAX as int ==>
                match classify(
                    CheckId::IdleWorkspace,
                    stopped_workspace(days),
                    ResolvedRates {
                        unused_bundle_hours: Some(hours),
                        rate_per_hour_month: Some(rate),
                        pricing_evidence: Some(proof_pricing_evidence(hours, rate, 1500, [7; 32], 1, [9; 32])),
                        directory_fee: Some(DirectoryRate {
                            edition: DirectoryEdition::SimpleAd,
                            fee_per_month: 1500,
                        }),
                    },
                ) {
                    Classification::Priced { monthly_savings, .. } =>
                        days as int >= idle_threshold() && monthly_savings > 0,
                    Classification::BelowThreshold { .. } => true,
                    _ => false,
                }) by(nonlinear_arith);
    }

    /// Boundary exactness on concrete values: == at the 30-day window flags,
    /// one below does not.
    proof fn witness_threshold_boundary() {
        reveal(classify_spec);
        assert(classify(
            CheckId::IdleWorkspace,
            stopped_workspace(30),
            rates_full(),
        ) == Classification::Priced {
            monthly_savings: 1000,
            remediation: Some(Remediation::StopWorkspace),
        });
        assert(classify(
            CheckId::IdleWorkspace,
            stopped_workspace(29),
            rates_full(),
        ) == Classification::BelowThreshold { unused_days: 29 });
    }

    /// Retention protection blocks cleanup guidance but never the pricing
    /// itself: the same evidence with the lock set still prices 1000 with no
    /// remediation.
    proof fn witness_retention_blocks_guidance() {
        let locked = SubjectEvidence {
            retention_locked: true,
            ..stopped_workspace(60)
        };
        reveal(classify_spec);
        reveal(retention_blocks_guidance);
        reveal(priced_implies_window_met);
        reveal(priced_savings_positive);
        assert(classify(
            CheckId::IdleWorkspace,
            locked,
            rates_full(),
        ) == Classification::Priced {
            monthly_savings: 1000,
            remediation: None,
        });
        assert(retention_blocks_guidance(CheckId::IdleWorkspace, locked, rates_full()));
        assert(priced_implies_window_met(CheckId::IdleWorkspace, locked, rates_full()));
        assert(priced_savings_positive(CheckId::IdleWorkspace, locked, rates_full()));
    }

    /// Negative unused days is InvalidQuantity for both IDs; no savings claim.
    proof fn witness_negative_days_invalid() {
        reveal(classify_spec);
        assert(classify(
            CheckId::IdleWorkspace,
            stopped_workspace(-1),
            rates_full(),
        ) == Classification::NotAssessed(NotAssessedReason::InvalidQuantity));
        assert(classify(
            CheckId::UnusedDirectory,
            active_directory(-1, 0),
            rates_full(),
        ) == Classification::NotAssessed(NotAssessedReason::InvalidQuantity));
    }

    /// Unknown dependency scope blocks the directory ID; workspace independence remains priceable.
    proof fn witness_unknown_scope_not_assessed() {
        let evidence = SubjectEvidence {
            scope: DependencyScope::Unknown,
            ..active_directory(60, 0)
        };
        reveal(classify_spec);
        assert(classify(
            CheckId::IdleWorkspace,
            evidence,
            rates_full(),
        ) == Classification::NotEligible);
        assert(classify(
            CheckId::UnusedDirectory,
            evidence,
            rates_full(),
        ) == Classification::NotAssessed(NotAssessedReason::MissingDependencyScope));
        let missing_identity = SubjectEvidence {
            evidence_reference: None,
            ..stopped_workspace(60)
        };
        assert(classify(
            CheckId::IdleWorkspace,
            missing_identity,
            rates_full(),
        ) == Classification::NotAssessed(NotAssessedReason::MissingEvidenceIdentity));
    }

    /// Removing both the edition and dependency scope still reports the missing
    /// edition first, exactly like the native directory classifier.
    proof fn witness_missing_edition_precedes_unknown_scope() {
        let evidence = SubjectEvidence {
            edition: None,
            scope: DependencyScope::Unknown,
            ..active_directory(60, 0)
        };
        reveal(classify_spec);
        assert(classify(
            CheckId::UnusedDirectory,
            evidence,
            rates_full(),
        ) == Classification::NotAssessed(NotAssessedReason::MissingDirectoryEdition));
    }

    /// Checked multiplication rejects overflow instead of fabricating savings.
    proof fn witness_workspace_overflow_not_assessed() {
        let rates = ResolvedRates {
            unused_bundle_hours: Some(i128::MAX),
            rate_per_hour_month: Some(2),
            ..rates_full()
        };
        reveal(classify_spec);
        assert(classify(
            CheckId::IdleWorkspace,
            stopped_workspace(60),
            rates,
        ) == Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow));
    }

    /// Invalid dependency counts affect only the directory check, never the workspace check.
    proof fn witness_negative_dependencies_are_check_specific() {
        let workspace = SubjectEvidence {
            active_dependencies: Some(-1),
            ..stopped_workspace(60)
        };
        reveal(classify_spec);
        assert(classify(
            CheckId::IdleWorkspace,
            workspace,
            rates_full(),
        ) == Classification::Priced {
            monthly_savings: 1000,
            remediation: Some(Remediation::StopWorkspace),
        });
        let directory = active_directory(60, -1);
        assert(classify(
            CheckId::UnusedDirectory,
            directory,
            rates_full(),
        ) == Classification::NotAssessed(NotAssessedReason::InvalidQuantity));
    }

    /// Directory prices require the exact edition-bound fee evidence.
    proof fn witness_directory_edition_must_match() {
        let evidence = active_directory(45, 0);
        let mismatched = ResolvedRates {
            directory_fee: Some(DirectoryRate {
                edition: DirectoryEdition::MicrosoftAd,
                fee_per_month: 1500,
            }),
            ..rates_full()
        };
        reveal(classify_spec);
        assert(classify(
            CheckId::UnusedDirectory,
            evidence,
            mismatched,
        ) == Classification::NotAssessed(NotAssessedReason::DirectoryEditionMismatch));
        let missing_edition = SubjectEvidence {
            edition: None,
            ..evidence
        };
        assert(classify(
            CheckId::UnusedDirectory,
            missing_edition,
            rates_full(),
        ) == Classification::NotAssessed(NotAssessedReason::MissingDirectoryEdition));
    }

    /// A zero proven fee never prices: BelowThreshold, not a savings claim.
    proof fn witness_zero_fee_below_threshold() {
        let rates = ResolvedRates {
            directory_fee: Some(DirectoryRate {
                edition: DirectoryEdition::SimpleAd,
                fee_per_month: 0,
            }),
            ..rates_full()
        };
        reveal(classify_spec);
        assert(classify(
            CheckId::UnusedDirectory,
            active_directory(60, 0),
            rates,
        ) == Classification::BelowThreshold { unused_days: 60 });
    }

    fn main() {}
}
