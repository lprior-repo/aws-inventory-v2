fn facts_config(target_set_digest: &[u8; 32]) -> LoadBalancerConfiguration {
    LoadBalancerConfiguration {
        scheme: LoadBalancerScheme::InternetFacing,
        availability_zones_digest: [1; 32],
        listener_rules_digest: [2; 32],
        target_set_digest: *target_set_digest,
    }
}

fn pair_observation(
    subject: u64,
    first: u64,
    second: u64,
    first_configuration: &Option<LoadBalancerConfiguration>,
    second_configuration: &Option<LoadBalancerConfiguration>,
) -> Observation<u64> {
    let mut observation = observation(Duplicate, subject);
    observation.signal.as_mut().required().duplicate_pair = Some(DuplicatePairEvidence {
        first_load_balancer: first,
        second_load_balancer: second,
        first_configuration: *first_configuration,
        second_configuration: *second_configuration,
        configuration_window: Some(INTERVAL),
        ownership: PairOwnership::Redundant,
    });
    observation
}

#[test]
fn pair_ids_equal_is_true_only_when_both_sides_name_the_same_load_balancer() {
    let same = pair_observation(7, 7, 7, &None, &None);
    let distinct = pair_observation(7, 7, 8, &None, &None);

    assert!(subject_facts(&same, None).pair_ids_equal);
    assert!(!subject_facts(&distinct, None).pair_ids_equal);
}

#[test]
fn subject_in_pair_is_true_for_either_side_and_false_for_a_subject_in_neither() {
    let first_side = pair_observation(7, 7, 8, &None, &None);
    let second_side = pair_observation(8, 7, 8, &None, &None);
    let neither = pair_observation(9, 7, 8, &None, &None);

    assert!(subject_facts(&first_side, None).subject_in_pair);
    assert!(subject_facts(&second_side, None).subject_in_pair);
    assert!(!subject_facts(&neither, None).subject_in_pair);
}

#[test]
fn configurations_equal_requires_both_configurations_and_identical_fields() {
    let base = facts_config(&[3; 32]);
    let same = pair_observation(7, 7, 8, &Some(base), &Some(base));
    let differing = pair_observation(7, 7, 8, &Some(base), &Some(facts_config(&[4; 32])));
    let missing = pair_observation(7, 7, 8, &Some(base), &None);

    assert!(subject_facts(&same, None).configurations_equal);
    assert!(!subject_facts(&differing, None).configurations_equal);
    assert!(!subject_facts(&missing, None).configurations_equal);
}

#[test]
fn price_subject_matches_accepts_no_price_and_the_observed_subject_only() {
    let observation = observation(Duplicate, 7);

    assert!(subject_facts(&observation, None).price_subject_matches);
    assert!(subject_facts(&observation, Some(7)).price_subject_matches);
    assert!(!subject_facts(&observation, Some(8)).price_subject_matches);
}

#[test]
fn facts_are_all_false_without_a_duplicate_pair_or_signal() {
    let mut without_pair = observation(Duplicate, 7);
    without_pair.signal.as_mut().required().duplicate_pair = None;
    let mut without_signal = observation(Duplicate, 7);
    without_signal.signal = None;

    for observation in [without_pair, without_signal] {
        let facts = subject_facts(&observation, None);
        assert!(!facts.pair_ids_equal);
        assert!(!facts.subject_in_pair);
        assert!(!facts.configurations_equal);
    }
}
