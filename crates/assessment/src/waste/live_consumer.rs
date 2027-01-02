use crate::evidence::fact::{EvidenceReference, StableId};
use crate::evidence::view::{AssessmentView, FindingView, SectionView};
use crate::report::csv::savings::{BillingPeriod, SavingsInputError, SavingsRecommendationInput};
use inventory_core::inventory::ResourceKey;

pub(super) use super::bindings::collect_bindings;

pub(super) struct FirstSeen<K, V>(std::collections::HashMap<K, V>);

impl<K: Eq + std::hash::Hash, V: Copy> FirstSeen<K, V> {
    pub(super) fn try_new<E>(limit: usize, error: E) -> Result<Self, E> {
        let mut index = std::collections::HashMap::new();
        index.try_reserve(limit).map_err(|_| error)?;
        Ok(Self(index))
    }

    pub(super) fn prior(&mut self, key: K, value: V) -> Option<V> {
        use std::collections::hash_map::Entry;
        match self.0.entry(key) {
            Entry::Occupied(entry) => Some(*entry.get()),
            Entry::Vacant(entry) => {
                entry.insert(value);
                None
            }
        }
    }

    pub(super) fn get(&self, key: &K) -> Option<V> {
        self.0.get(key).copied()
    }
}

pub(super) fn collect_first_valid<'a, I, R, K: Ord + std::hash::Hash>(
    inputs: &'a [I],
    classify: impl FnMut(&I) -> (R, bool),
    identity: impl Fn(&'a I) -> K,
) -> Vec<R> {
    collect_bindings(
        inputs,
        identity,
        classify,
        |accepted| *accepted,
        |existing, accepted, result, valid| {
            if valid {
                *existing = result;
                *accepted = true;
            }
        },
    )
}

pub(crate) fn hash_option_i128(hasher: &mut blake3::Hasher, value: Option<i128>) {
    match value {
        Some(present_value) => {
            hasher.update(&[1]);
            hasher.update(&present_value.to_le_bytes());
        }
        None => {
            hasher.update(&[0]);
        }
    }
}

pub(crate) fn source_link_matches(
    section: &SectionView<'_>,
    finding: &FindingView<'_>,
    source: &[u8],
) -> bool {
    section
        .source_links()
        .iter()
        .any(|link| link.resource() == finding.resource() && link.evidence_source() == source)
}

pub(crate) fn is_historical(view: &AssessmentView<'_>, finding: &FindingView<'_>) -> bool {
    view.historical_sections()
        .iter()
        .flat_map(|section| section.findings())
        .any(|historical| historical.finding() == finding.finding())
}

pub(super) fn unique_current_finding<'data>(
    view: &AssessmentView<'data>,
    source: &[u8],
    matches: impl Fn(&SectionView<'data>, &FindingView<'data>) -> bool,
) -> Option<FindingView<'data>> {
    let mut candidates = view.sections().iter().flat_map(|section| {
        let matches_ref = &matches;
        section.findings().iter().copied().filter(move |finding| {
            matches_ref(section, finding)
                && source_link_matches(section, finding, source)
                && !is_historical(view, finding)
        })
    });
    let finding = candidates.next()?;
    candidates.next().is_none().then_some(finding)
}

pub(super) fn verified_result<'a, 'data, T>(
    view: &AssessmentView<'data>,
    finding: &FindingView<'data>,
    items: &'a [T],
    matching_source: impl Fn(&T) -> Option<&[u8]>,
    resolve: impl FnOnce(&AssessmentView<'data>, &T) -> Option<FindingView<'data>>,
) -> Result<Option<(&'a T, FindingView<'data>)>, SavingsInputError> {
    let Some(section) = view
        .sections()
        .iter()
        .find(|s| s.findings().contains(finding))
    else {
        return Ok(None);
    };
    if is_historical(view, finding)
        || !source_link_matches(section, finding, finding.finding().evidence_source())
    {
        return Ok(None);
    }
    let mut results = items.iter().filter(|item| {
        matching_source(item).is_some_and(|source| source_link_matches(section, finding, source))
    });
    let result = results.next().ok_or(SavingsInputError::InvalidAmount)?;
    if results.next().is_some() {
        return Err(SavingsInputError::InvalidAmount);
    }
    let expected = resolve(view, result).ok_or(SavingsInputError::InvalidAmount)?;
    if finding != &expected {
        return Err(SavingsInputError::InvalidAmount);
    }
    Ok(Some((result, expected)))
}

pub(crate) fn format_priced_amount(micros: i128) -> String {
    super::decimal::micros(micros, super::decimal::Style::WholeCents)
}

pub(crate) fn priced_amount_text(micros: i128) -> Result<String, SavingsInputError> {
    if micros <= 0 {
        return Err(SavingsInputError::InvalidAmount);
    }
    Ok(format_priced_amount(micros))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SavingsOutcome<Reason> {
    Priced { monthly_savings_micros: i128 },
    NotPriced { reason: Reason },
    NotEligible,
    BelowThreshold,
}

impl<Reason> SavingsOutcome<Reason> {
    pub(crate) fn amount_text(&self) -> Result<Option<String>, SavingsInputError> {
        match self {
            Self::Priced {
                monthly_savings_micros,
            } => priced_amount_text(*monthly_savings_micros).map(Some),
            Self::NotPriced { .. } | Self::NotEligible | Self::BelowThreshold => Ok(None),
        }
    }
}

pub(crate) fn binding_matches_identity(
    resource: &ResourceKey,
    source: &str,
    stable_id: &StableId,
    finding: &FindingView<'_>,
) -> bool {
    resource == finding.resource()
        && resource.id.as_str().as_bytes() == finding.finding().subject_key()
        && source.as_bytes() == finding.finding().evidence_source()
        && stable_id == &finding.stable_id()
}

pub(crate) fn binding_matches_observation(
    evidence_reference: &EvidenceReference,
    period: u64,
    finding: &FindingView<'_>,
) -> bool {
    evidence_reference == &finding.finding().selected_provenance().evidence_reference()
        && period == finding.finding().period()
}

pub(crate) fn priced_micros<Reason>(outcome: &SavingsOutcome<Reason>) -> Option<i128> {
    match outcome {
        SavingsOutcome::Priced {
            monthly_savings_micros,
        } if *monthly_savings_micros > 0 => Some(*monthly_savings_micros),
        SavingsOutcome::Priced { .. }
        | SavingsOutcome::NotPriced { .. }
        | SavingsOutcome::NotEligible
        | SavingsOutcome::BelowThreshold => None,
    }
}

macro_rules! impl_recommendations {
    ($assessment:ty, borrow_classification $(, publication: $publication:ident)?) => {
        live_consumer::impl_recommendations!(
            @implement $assessment, borrow_classification $(, publication: $publication)?
        );
    };
    ($assessment:ty $(, publication: $publication:ident)?) => {
        live_consumer::impl_recommendations!(
            @implement $assessment, by_value $(, publication: $publication)?
        );
    };
    (@implement $assessment:ty, $outcome_mode:ident $(, publication: $publication:ident)?) => {
        pub fn recommendations<'view>(
            view: &'view AssessmentView<'view>,
            assessment: &$assessment,
        ) -> Vec<SavingsRecommendation<'view>> {
            live_consumer::project_recommendations(
                view,
                &assessment.items,
                |result| {
                    !matches!(result.classification, Classification::NotEligible)
                        $(&& (!matches!(result.classification, Classification::Priced { .. })
                            || assessment.$publication.contains(result)))?
                },
                finding_for_result,
                |result, finding| SavingsRecommendation {
                    check: result.check,
                    finding,
                    outcome: live_consumer::impl_recommendations!(@outcome result, $outcome_mode),
                },
            )
        }

        pub fn current_recommendations<'view>(
            view: &'view AssessmentView<'view>,
            assessment: &$assessment,
        ) -> Vec<SavingsRecommendation<'view>> {
            recommendations(view, assessment)
        }

        pub fn priced_amount_text(recommendation: &SavingsRecommendation<'_>) -> Option<String> {
            recommendation.priced_monthly_savings_micros().map(live_consumer::format_priced_amount)
        }
    };
    (@outcome $result:ident, by_value) => {
        outcome_from_classification($result.classification)
    };
    (@outcome $result:ident, borrow_classification) => {
        outcome_from_classification(&$result.classification)
    };
}

pub(crate) use impl_recommendations;

macro_rules! impl_savings_input {
    ($assessment:ty $(, coverage: $coverage:path)? $(, publication: $publication:ident)?) => {
        pub fn savings_input<'view, 'data>(
            view: &AssessmentView<'data>,
            assessment: &$assessment,
            recommendation: &SavingsRecommendation<'data>,
            amount: Option<&'view str>,
            currency: &'view str,
            billing_period: BillingPeriod,
        ) -> Result<Option<SavingsRecommendationInput<'view>>, SavingsInputError>
        where
            'data: 'view,
        {
            if matches!(
                recommendation.outcome,
                SavingsOutcome::Priced {
                    monthly_savings_micros,
                } if monthly_savings_micros <= 0
            ) {
                return Err(SavingsInputError::InvalidAmount);
            }
            $(if recommendation.finding.coverage_class() != $coverage {
                return Ok(None);
            })?
            let Some(validated) = live_consumer::validated_savings(
                live_consumer::verified_result(
                    view,
                    &recommendation.finding,
                    assessment.items(),
                    |result| {
                        (result.check == recommendation.check
                            && result_evidence_matches(result, &recommendation.finding))
                        .then_some(result.binding.source.as_bytes())
                    },
                    finding_for_result,
                )?,
                |result| outcome_from_classification(result.classification),
                &recommendation.outcome,
                |outcome: &SavingsOutcome| outcome.amount_text(),
                amount,
                live_consumer::impl_savings_input!(@validate assessment, recommendation $(, $publication)?),
            )?
            else {
                return Ok(None);
            };
            live_consumer::validate_savings_metadata(currency, billing_period)?;
            live_consumer::build_savings_input(validated, currency, billing_period).map(Some)
        }
    };
    (@validate $assessment:ident, $recommendation:ident) => { |_| Ok(()) };
    (@validate $assessment:ident, $recommendation:ident, $publication:ident) => {
        |result| {
            if matches!($recommendation.outcome, SavingsOutcome::Priced { .. })
                && !$assessment.$publication.contains(result)
            {
                return Err(SavingsInputError::InvalidAmount);
            }
            Ok(())
        }
    };
}

pub(crate) use impl_savings_input;

macro_rules! savings_recommendation {
    () => {
        #[derive(Clone, Debug, PartialEq)]
        pub struct SavingsRecommendation<'view> {
            pub check: CheckId,
            pub finding: FindingView<'view>,
            pub outcome: SavingsOutcome,
        }
    };
}

pub(crate) use savings_recommendation;

macro_rules! impl_savings_recommendation_accessors {
    ($name:ident, priced) => {
        $crate::waste::live_consumer::impl_savings_recommendation_accessors!($name);
        impl $name<'_> {
            pub fn priced_monthly_savings_micros(&self) -> Option<i128> {
                $crate::waste::live_consumer::priced_micros(&self.outcome)
            }
        }
    };
    ($name:ident) => {
        impl<'view> $name<'view> {
            pub fn subject_id(&self) -> &str {
                self.finding.resource().id.as_str()
            }

            pub fn check_id(&self) -> &'static str {
                self.check.as_str()
            }

            pub fn evidence_reference(&self) -> $crate::evidence::fact::EvidenceReference {
                self.finding
                    .finding()
                    .selected_provenance()
                    .evidence_reference()
            }

            pub fn evidence_period(&self) -> u64 {
                self.finding.finding().period()
            }

            pub fn rule_id(&self) -> &[u8] {
                self.finding.finding().rule_id()
            }
        }
    };
}

pub(crate) use impl_savings_recommendation_accessors;

macro_rules! impl_bound_batch {
    ($input:ident, $result:ident, $policy:ident, $rates:ident, $assess:ident, $request:ident, $assessment:ident) => {
        pub fn classify_batch(
            view: &AssessmentView<'_>,
            inputs: &[$input],
            policy: $policy,
            rates: $rates,
        ) -> Vec<$result> {
            $crate::waste::live_consumer::collect_first_valid(
                inputs,
                |input| {
                    let mut result = $result {
                        binding: input.binding.clone(),
                        check: input.check,
                        evidence: input.evidence,
                        classification: classify(input.check, input.evidence, policy, rates),
                    };
                    let binding_valid = finding_for_result(view, &result).is_some();
                    if !binding_valid
                        && matches!(
                            result.classification,
                            Classification::Priced { .. }
                                | Classification::BelowThreshold { .. }
                                | Classification::NotAssessed(NotAssessedReason::MissingRate)
                        )
                    {
                        result.classification =
                            Classification::NotAssessed(NotAssessedReason::InvalidBinding);
                    }
                    (result, binding_valid)
                },
                |input| {
                    (
                        &input.binding.stable_id,
                        input.check.as_str(),
                        &input.binding.resource,
                        input.binding.source.as_str(),
                    )
                },
            )
        }

        pub fn $assess(view: &AssessmentView<'_>, request: &$request) -> $assessment {
            let mut items = classify_batch(view, &request.inputs, request.policy, request.rates);
            let (priced_total_monthly_savings, publication) =
                $crate::waste::live_consumer::publish_checked(
                    &mut items,
                    |item| match item.classification {
                        Classification::Priced { monthly_savings } => Some(monthly_savings),
                        _ => None,
                    },
                    |item| {
                        item.classification =
                            Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow)
                    },
                );
            $assessment {
                items,
                priced_total_monthly_savings,
                publication,
            }
        }

        fn result_identity_matches(result: &$result, finding: &FindingView<'_>) -> bool {
            finding.finding().rule_id() == result.check.as_str().as_bytes()
                && result.binding.matches_identity(finding)
        }

        fn result_evidence_matches(result: &$result, finding: &FindingView<'_>) -> bool {
            result_identity_matches(result, finding) && result.binding.matches_observation(finding)
        }

        fn finding_for_result<'view>(
            view: &AssessmentView<'view>,
            result: &$result,
        ) -> Option<FindingView<'view>> {
            $crate::waste::live_consumer::unique_current_finding(
                view,
                result.binding.source.as_bytes(),
                |_, finding| result_identity_matches(result, finding),
            )
            .filter(|finding| result.binding.matches_observation(finding))
        }
    };
}

pub(crate) use impl_bound_batch;

macro_rules! impl_binding_matches {
    ($name:ident) => {
        impl $name {
            fn matches_identity(&self, finding: &FindingView<'_>) -> bool {
                $crate::waste::live_consumer::binding_matches_identity(
                    &self.resource,
                    &self.source,
                    &self.stable_id,
                    finding,
                )
            }

            fn matches_observation(&self, finding: &FindingView<'_>) -> bool {
                $crate::waste::live_consumer::binding_matches_observation(
                    &self.evidence_reference,
                    self.period,
                    finding,
                )
            }
        }
    };
}

pub(crate) use impl_binding_matches;

macro_rules! impl_outcome_from_classification {
    ($classification:ident, $outcome:ident) => {
        fn outcome_from_classification(classification: $classification) -> $outcome {
            match classification {
                $classification::Priced { monthly_savings } => $outcome::Priced {
                    monthly_savings_micros: monthly_savings,
                },
                $classification::BelowThreshold { .. } => $outcome::BelowThreshold,
                $classification::NotAssessed(reason) => $outcome::NotPriced { reason },
                $classification::NotEligible => $outcome::NotEligible,
            }
        }
    };
}

pub(crate) use impl_outcome_from_classification;

pub(crate) fn project_recommendations<'view, 'data, R, S>(
    view: &'view AssessmentView<'data>,
    items: &[R],
    include: impl Fn(&R) -> bool,
    finding_for: impl Fn(&AssessmentView<'data>, &R) -> Option<FindingView<'data>>,
    project: impl Fn(&R, FindingView<'data>) -> S,
) -> Vec<S> {
    items
        .iter()
        .filter(|result| include(result))
        .filter_map(|result| Some(project(result, finding_for(view, result)?)))
        .collect()
}

pub(crate) fn publish_checked<R: Clone>(
    items: &mut [R],
    priced: impl Fn(&R) -> Option<i128>,
    mark_overflow: impl Fn(&mut R),
) -> (i128, Vec<R>) {
    let total = items
        .iter()
        .filter_map(&priced)
        .try_fold(0_i128, i128::checked_add);
    let Some(present_total) = total else {
        for item in items {
            if priced(item).is_some() {
                mark_overflow(item);
            }
        }
        return (0, Vec::new());
    };
    let publication = items
        .iter()
        .filter(|item| priced(item).is_some())
        .cloned()
        .collect();
    (present_total, publication)
}

pub(crate) struct ValidatedSavings<'data, 'view> {
    pub finding: FindingView<'data>,
    pub amount: &'view str,
}

pub(crate) fn validated_savings<'view, 'data, R, O>(
    verified: Option<(&R, FindingView<'data>)>,
    outcome_of: impl Fn(&R) -> O,
    expected_outcome: &O,
    amount_text: impl Fn(&O) -> Result<Option<String>, SavingsInputError>,
    amount: Option<&'view str>,
    validate: impl FnOnce(&R) -> Result<(), SavingsInputError>,
) -> Result<Option<ValidatedSavings<'data, 'view>>, SavingsInputError>
where
    O: PartialEq,
    'data: 'view,
{
    let Some((result, expected_finding)) = verified else {
        return Ok(None);
    };
    let actual_outcome = outcome_of(result);
    if expected_outcome != &actual_outcome {
        return Err(SavingsInputError::InvalidAmount);
    }
    validate(result)?;
    let expected_amount = amount_text(&actual_outcome)?;
    if amount != expected_amount.as_deref() {
        return Err(SavingsInputError::InvalidAmount);
    }
    match amount {
        Some(present_amount) => Ok(Some(ValidatedSavings {
            finding: expected_finding,
            amount: present_amount,
        })),
        None => Ok(None),
    }
}

pub(crate) fn validate_savings_metadata(
    currency: &str,
    billing_period: BillingPeriod,
) -> Result<(), SavingsInputError> {
    if currency != "USD" {
        return Err(SavingsInputError::InvalidCurrency);
    }
    if billing_period != BillingPeriod::Monthly {
        return Err(SavingsInputError::InvalidAmount);
    }
    Ok(())
}

pub(crate) fn build_savings_input<'view, 'data>(
    validated: ValidatedSavings<'data, 'view>,
    currency: &'view str,
    billing_period: BillingPeriod,
) -> Result<SavingsRecommendationInput<'view>, SavingsInputError>
where
    'data: 'view,
{
    SavingsRecommendationInput::new(
        validated.finding,
        Some(validated.amount),
        currency,
        billing_period,
    )
}

#[cfg(test)]
mod tests {
    #[test]
    fn overflowing_publications_are_all_rejected_and_exact_boundary_recovers() {
        let publish = |items: &mut [Option<i128>]| {
            super::publish_checked(items, |item| *item, |item| *item = None)
        };
        for mut items in [
            [Some(i128::MAX), None, Some(1)],
            [Some(1), None, Some(i128::MAX)],
        ] {
            assert_eq!(publish(&mut items), (0, Vec::new()));
            assert_eq!(items, [None; 3]);
        }
        let mut items = [Some(i128::MAX - 1), None, Some(1)];
        assert_eq!(
            publish(&mut items),
            (i128::MAX, vec![Some(i128::MAX - 1), Some(1)])
        );
    }
    use super::collect_first_valid;

    #[test]
    fn promotion_keeps_accepted_bindings_and_recovers_earlier_missing_evidence() {
        for count in [15, 16, 17, 64, 65, 127, 128, 129] {
            let mut rows: Vec<_> = (0..count).map(|key| (key, -1)).collect();
            rows.insert(1, (0, 7));
            rows.extend([(0, 8), (1, 9), (count - 1, 10), (1, 11)]);
            let selected = collect_first_valid(&rows, |row| (*row, row.1 > 0), |row| &row.0);
            let mut expected: Vec<_> = (0..count).map(|key| (key, -1)).collect();
            expected[0].1 = 7;
            expected[1].1 = 9;
            expected[count - 1].1 = 10;
            assert_eq!(selected, expected);
        }
    }

    #[test]
    fn first_valid_replaces_in_place_and_never_reorders_unresolved_bindings() {
        let rows = [(3, -1), (1, -2), (2, 4), (3, 5), (3, 6), (1, -7), (2, -8)];
        let repeated = rows.repeat(6);
        for batch in [rows.as_slice(), repeated.as_slice()] {
            let selected = collect_first_valid(batch, |row| (*row, row.1 > 0), |row| &row.0);
            assert_eq!(selected, [(3, 5), (1, -2), (2, 4)]);
        }
    }
}
