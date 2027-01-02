use super::*;
use crate::overlay::{Origin, builtin::model_deferrals};
use sha2::{Digest, Sha256};
use std::path::PathBuf;

type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

const PINNED: &[(&str, &str, usize, &str)] = &[
    (
        "api-gateway",
        "2015-07-09",
        102,
        "1b03a287b3674c58db34fe2bbc02a0c02d5190e444e0b352a0869284396aefca",
    ),
    (
        "apigatewayv2",
        "2018-11-29",
        89,
        "26cbac4cb674af7a8fa8f10cad436e38a7078796ab61830b308eb9bd99b5983f",
    ),
    (
        "bedrock-agentcore",
        "2024-02-28",
        63,
        "38fb5f6d8c43683b2973b7ebbad79c27a2cb08eb81fa18b4481afce7fd6e07c8",
    ),
    (
        "cloudwatchomni",
        "2025-01-01",
        51,
        "9df2caaea6750b625d1d28649e73368d6def4a483dda616f109b0397f303768e",
    ),
    (
        "amplify",
        "2017-07-25",
        31,
        "aa0a272c1ef999d4f5f04e879599c902c46b436b557c0fedf11a15c61b15c1bf",
    ),
    (
        "amplifybackend",
        "2020-08-11",
        30,
        "6be0ef79e6af3a3dd3559a7afd721db2ef8cb68a4d77aab878c5b4ce52ab0f21",
    ),
    (
        "amplifyuibuilder",
        "2021-08-11",
        25,
        "5aa63c2b066d6867e9b054345dbba032226c4551e8d6d07112d5eb6daf35dd98",
    ),
    (
        "bcm-pricing-calculator",
        "2024-06-19",
        31,
        "2f7125f920aad588e9ec875102b966e8acf1f81450a611dddc20387b150e7cb7",
    ),
    (
        "bedrock-data-automation",
        "2023-07-26",
        24,
        "dce2eebe94f0c45309cc2ac8f0b1d645f8056e9b382ff02ba33473bf9212192d",
    ),
    (
        "comprehendmedical",
        "2018-10-30",
        21,
        "06bd0357a7af99fc20416584bce7a90fa65d3069093fc4612c2af350e73d22c5",
    ),
    (
        "continuum",
        "2022-07-26",
        29,
        "9a90324bf586ab4d849a31016dd42f33fb2d4093dab1951c8e02869578d1f500",
    ),
    (
        "appfabric",
        "2023-05-19",
        20,
        "fda347298eb87a50fe01bec9f3708f224ce97b24edc187e5aaf57872ee3c079d",
    ),
    (
        "appflow",
        "2020-08-23",
        17,
        "1a36c1d2a74bad4ecc23f21dd8d5cd8d2c1b049df685ac4406549bfc30c01062",
    ),
    (
        "appintegrations",
        "2020-07-29",
        15,
        "df39b99a65a808905741c5907f346f7f6ec54b36e15eacd1b728f58aca3dae01",
    ),
    (
        "arc-region-switch",
        "2022-07-26",
        19,
        "e19bd72486c182c8ee1ca752b82cb3ae70a287daa6b84e41c94581ca9336a948",
    ),
    (
        "backup-gateway",
        "2021-01-01",
        19,
        "786e3b995282099fbfa2fb7ff2c717c8a70134ada8533e0ed1878125c05f329a",
    ),
    (
        "braket",
        "2019-09-01",
        15,
        "75effeb4317b3394baa022f14700987eed6eb8be8463b65b7c9035b99220eabf",
    ),
    (
        "chatbot",
        "2017-10-11",
        23,
        "2bccfdf62a7a5073bba2e7355ff12ac701db3ed1172f9938601624ca111ae6cc",
    ),
    (
        "codeconnections",
        "2023-12-01",
        21,
        "c7feb4ca6d5c13c193fed1076795887f559558704477789f0866377e926a8807",
    ),
    (
        "codeguruprofiler",
        "2019-07-18",
        20,
        "f153a7c285379bb40f0be579ce02a1664aff9896dc64b2c135a896af110fb7cd",
    ),
    (
        "codestar-connections",
        "2019-12-01",
        21,
        "c7feb4ca6d5c13c193fed1076795887f559558704477789f0866377e926a8807",
    ),
    (
        "compute-optimizer-automation",
        "2025-09-22",
        16,
        "f26564dba92941ecc7d8cddf47f2c810bf6660a473236def54d229a11f3b7564",
    ),
    (
        "connectcampaigns",
        "2021-01-30",
        20,
        "f69e0d701b398986515fa274e16e1dbf727b0990207cfc7d62871d343a37335e",
    ),
    (
        "connectcampaignsv2",
        "2024-04-23",
        35,
        "8b778979083fc00d6624abec6c67461018e6c922a299b6d1fd8f1a3c3ca5d47e",
    ),
    (
        "connect",
        "2017-08-08",
        335,
        "5fb9d576ddc68f190c89e831681ea02e6610c520bf6880675dc0bc3defc30fcc",
    ),
    (
        "bedrock-agentcore-control",
        "2023-06-05",
        120,
        "1134a56401897badaad6bf58be08d3fe81d78651731204cb8108d60f0d15b85e",
    ),
    (
        "customer-profiles",
        "2020-08-15",
        106,
        "7b070e1aebc899f8d3436a3391374bbe6fdbda26b64e02c09ba674a71f98875f",
    ),
    (
        "cognito-identity-provider",
        "2016-04-18",
        100,
        "dba3d421ded72def480135756103ceed1a2c27a182b2b571a195c62a4f17a0f5",
    ),
    (
        "cleanrooms",
        "2022-02-17",
        87,
        "fbceea8c40f359e0b9319e3ef880bc04d4b055262983bf30b3dd839dc3d246f4",
    ),
    (
        "codecommit",
        "2015-04-13",
        72,
        "b555a009417ccb0da8e8d4d813c999e31fbf046437b01ae61b8bc5a068142375",
    ),
    (
        "backup",
        "2018-11-15",
        74,
        "aa1e8ca99f2813fd3966bbdb8a040ffac4b998116aa68d7022c3463ea1ae0283",
    ),
    (
        "chime-sdk-voice",
        "2022-08-03",
        74,
        "df9d1d6653c818720066b17deb4a32afac03ff966e2c4d158cc1aab0457d4f94",
    ),
    (
        "cloudwatch-logs",
        "2014-03-28",
        71,
        "879401c4c8702c2ab72bcc44e1ee7cf48d067b7883459f1d2f385d9e036eba33",
    ),
    (
        "bedrock",
        "2023-04-20",
        66,
        "616a8c7b1d1c91e1cff0cf201585d64d40cbf9b74f0e66307f60e873d5223d0e",
    ),
    (
        "bedrock-agent",
        "2023-06-05",
        61,
        "908a48af5f9a53144adea477e131c5c12db2fef7033239fb88918a24f9808666",
    ),
    (
        "config-service",
        "2014-11-12",
        68,
        "6f17db170a3d03bdb2ea9af1d1f8f9e131b62eb3017693b57990167df3fe3fc9",
    ),
    (
        "appstream",
        "2016-12-01",
        70,
        "ba1d7df483d1726142fb7d7089887248560b6280fdf5f2262ab3f63f87998fad",
    ),
    (
        "athena",
        "2017-05-18",
        59,
        "6890e15e1d94bfeab43b2a03149a56861af7fd1e555f01569a870ca9578c7dd5",
    ),
    (
        "cloudformation",
        "2010-05-15",
        50,
        "af03438c7c196fbc4dd066c445048aaf92ec8599ee159867f4fda0cbcc178929",
    ),
    (
        "auditmanager",
        "2017-07-25",
        46,
        "ef86bf49533e93e68377c13246b80824ded329a6dedfc86bb3f99fd87dd87468",
    ),
    (
        "appsync",
        "2017-07-25",
        54,
        "8f08a08432ac876ae9a83814afb38af20b80f9d3e5f0c06321c26a3effa2e926",
    ),
    (
        "chime",
        "2018-05-01",
        47,
        "7482e695140dc8d1bbb7b7edfcc063d838a96a98f0d67a99e59fc2d6825c50ca",
    ),
    (
        "clouddirectory",
        "2017-01-11",
        42,
        "8693483eb8a89cb472058f33710d2f263100e62b36fff3f28eb4f61c123eb465",
    ),
    (
        "appconfig",
        "2019-10-09",
        38,
        "23a6f9f1d015e9868a4197fd624d3a3f68b7eb6da68667ec94dec96a280e2cfe",
    ),
    (
        "auto-scaling",
        "2011-01-01",
        40,
        "5e9bd2fa9857e0e7efbfb8d9d92bf3c0f04bb01bd4c96acd86c2025dade96169",
    ),
    (
        "cloudtrail",
        "2013-11-01",
        39,
        "a24ef7a9b50416d73fc22d653e0bc78315f3393c65f8ad4112afd3e86b97202a",
    ),
    (
        "codebuild",
        "2016-10-06",
        38,
        "aa6be3a639ec788ffeb1babc52dcc2e0bc0ab049470cdd34b9c5ecd92d4c5283",
    ),
    (
        "cloudwatch-events",
        "2015-10-07",
        35,
        "e9440b726d507384c8ca1d25d39b1d86d22b41ca5601b3e8560acc7a71d8b569",
    ),
    (
        "chime-sdk-messaging",
        "2021-05-15",
        35,
        "ede6d956ca1997154371c933e44735fba51aaac20bd7470fecba37392f7f40b8",
    ),
    (
        "codepipeline",
        "2015-07-09",
        34,
        "1b399e6649c8cf2a3970ca17313aae1dda2dd51966cb5760445a1e2124522bc5",
    ),
    (
        "codedeploy",
        "2014-10-06",
        32,
        "21ee2bd684f1e85a413cece75b3f1684e6f3d4c52480bfaf145b6598e2ea75bd",
    ),
    (
        "codeartifact",
        "2018-09-22",
        32,
        "fc49c54e3264243350eec738c9cf799aee364ef958e5750c75b44040b8600ca4",
    ),
    (
        "amp",
        "2020-08-01",
        32,
        "c7214a69bfb4839fc63d688e94458a6990fbf907de2be6ea1bb957da9b817ff4",
    ),
    (
        "accessanalyzer",
        "2019-11-01",
        32,
        "c037ddebe9fa6c2995a0daf2786e2eccc6f8e35dca04dff9e2b0dfc133108ea0",
    ),
    (
        "connectcases",
        "2022-10-03",
        28,
        "893abc65eda84a4826a60ff735163b0efdcf4e30fa1e8ca205f2aec84bd23158",
    ),
    (
        "acm",
        "2015-12-08",
        27,
        "796034aacec06cb5a5b6d62e513589d4eedb2e4fb67b591f7ec5d4cd16952fcd",
    ),
    (
        "billingconductor",
        "2021-07-30",
        26,
        "9c683c3c8ca7dcc7b36ef8b24ed2caa755a161e05dfcba45ae5c96e04e32853a",
    ),
    (
        "billing",
        "2023-09-07",
        26,
        "688f110f485f687645832c67b256e5bdf7f0313b7f6b3bc6324f989b1f4fb17b",
    ),
    (
        "appmonetization",
        "2022-07-26",
        45,
        "5b021c2f376bdec767ed7b41f1c7568d27f49904e7ae79caf9cc6174e62cacef",
    ),
    (
        "cloudextensions",
        "2026-11-29",
        13,
        "e4a24987c36ffc12190825b995b6d92b512d5788bea7a34c4ef8b2aa52e7890e",
    ),
    (
        "datazone",
        "2018-05-10",
        189,
        "06b4da9a7f652cfafa8e7c31cb4c74f2dec4aea9426e9caaef23daf87d0c63b0",
    ),
    (
        "deadline",
        "2023-10-12",
        113,
        "251331735d6af3825444af2ec3c17285dd5de72f9d0c95f68c2c2be109152a51",
    ),
    (
        "database-migration-service",
        "2016-01-01",
        76,
        "f3bf6d7aeaa9afb60ba71736f1996f4addffd04f08467479e45f9075c77589e4",
    ),
    (
        "directory-service",
        "2015-04-16",
        72,
        "50a6721b3d9d26a3337af018324b9d2d25422c68913a8902086275663753e61c",
    ),
    (
        "device-farm",
        "2015-06-23",
        59,
        "9756e0dc170b189dc69537b9418b9eec798049ac9fc65b6e135a3be01643a190",
    ),
    (
        "devops-agent",
        "2026-01-01",
        51,
        "5d9fa31000e08cea0356ac9be27b5cfcf81a5e7c9cbc3965213823d5263bd849",
    ),
    (
        "drs",
        "2020-02-26",
        56,
        "58f1e23fb0f8ee6f65e46cca8e5abda616614a526e5e137ac19a617ea2426cab",
    ),
    (
        "elasticache",
        "2015-02-02",
        57,
        "61dbcc7114e3648d01d90e83d6f364d9ed1796d70d7177ccf1011a74e0de0648",
    ),
    (
        "direct-connect",
        "2012-10-25",
        54,
        "c5d060b2bf5e3d1fcfc23586004d4ce18ec38a5f8b69765c17ff3751e22672a6",
    ),
    (
        "emr",
        "2009-03-31",
        51,
        "094fcd8b5862f47e12f055dd43847fb4033251cd8c02cf603569754a206ab668",
    ),
    (
        "frauddetector",
        "2019-11-15",
        53,
        "044d1ef9b64b84fbfcc8294c643ae246dcf401fc8ecc131390188b25908ff5d6",
    ),
    (
        "databrew",
        "2017-07-25",
        38,
        "ab47e670df1e05048b49547aacd626e01f5574fceee060886e3c9e5282ac61c8",
    ),
    (
        "dataexchange",
        "2017-07-25",
        30,
        "37dec9b417e4ae58024ffc6a4aa44b97194679fb868da3df135fdb0f23f4f794",
    ),
    (
        "elasticsearch-service",
        "2015-01-01",
        42,
        "ade246c249a89155354307137f49038b223aeb6200cd1a804ff5534ab96ee33d",
    ),
    (
        "ecr",
        "2015-09-21",
        45,
        "380ed4046c69119e9edb5a0b6866d4cd9553f824de6316dec8d547e0785ad513",
    ),
    (
        "docdb",
        "2014-10-31",
        41,
        "50527b26335da801355ba3f04608fe5f2f9b08523696b72fc3fd95d77a5280b2",
    ),
    (
        "eventbridge",
        "2015-10-07",
        41,
        "52f3bc3e9895d1700f87fe3d25198a03b3b919d5d3a9e3712f52111baa9ff586",
    ),
    (
        "fsx",
        "2018-03-01",
        36,
        "502faccab9298bcb7ba2bf6ca74442304d7f805adffbbe6dcb67e9cc39fba558",
    ),
    (
        "entityresolution",
        "2018-05-10",
        31,
        "adbc6f187f3eaa566f97ac501a17dd0d625d15f00aded4899115d5e233a89501",
    ),
    (
        "fms",
        "2018-01-01",
        30,
        "ab407681335ee43fd2465ee168dfd8555bea298240af9885f0e62510a13331d0",
    ),
    (
        "efs",
        "2015-02-01",
        25,
        "5fdfd30faa73aded97b6db85613b807c0d0434e9e7a0e8ab140ff417a86934ba",
    ),
    (
        "elastic-load-balancing",
        "2012-06-01",
        25,
        "83d435cad4a3309c62f42a0ece49db7460054451da6162902a9182f8f09cd8d2",
    ),
    (
        "detective",
        "2018-10-26",
        23,
        "2e381f86d2d4a113093cb437f920341daeb3eecfba11aece87ad964e7288aef0",
    ),
    (
        "elastic-beanstalk",
        "2010-12-01",
        23,
        "f8e20fa36a2a1fe7a4101051779377b02a2861068e63c41e9df564be3a89dd80",
    ),
    (
        "endusermessaging",
        "2026-09-21",
        21,
        "067b47bb6ae002bfa8d58cd51d2d9f6d9bbb642c12ea9dca2103dffd21d6de22",
    ),
    (
        "devops-guru",
        "2020-12-01",
        21,
        "e59f542c348396863f65e5aa6e8aeb1e4e416c25435ed126597d7309bfc7d185",
    ),
    (
        "elementalinference",
        "2018-11-14",
        20,
        "36ac693b38a4b5142c74bb30b2cecde863a100b0d81245873b74903f519410e8",
    ),
    (
        "emr-containers",
        "2020-10-01",
        20,
        "5610068b3983847e86b6f004932cbd8616b722de00cb22ec1aadada255548138",
    ),
    (
        "fis",
        "2020-12-01",
        20,
        "1c922b39fb7d203a0bc77f9f796dbfcbef130930370f83f665ef0942e6d9ca43",
    ),
    (
        "eventbridgev2",
        "2025-05-15",
        18,
        "6c8b02286dbbe9dae768016e3995af56e9ebbce8c2c71ef8ee481cfc2247b6da",
    ),
    (
        "evs",
        "2023-07-27",
        17,
        "a40eba8b4f14d3b14ce33400c37315962cfd9ad3b7fb45a5f34983040a6fb70b",
    ),
    (
        "emr-serverless",
        "2021-07-13",
        17,
        "d861e0d5a08ae8ec9ddeb7979e0e1565feae35d28530f9ce55125f6d6f0996f7",
    ),
    (
        "data-pipeline",
        "2012-10-29",
        16,
        "275c5f62c7e4498230a07a53cdd0120d67d54dc4578b3e91d2e0fab21321d99c",
    ),
    (
        "docdb-elastic",
        "2022-11-28",
        16,
        "9c566abbcb0509ff1693b303d82f247fb515c3b769d82f87e3c97bc139395d04",
    ),
    (
        "ecr-public",
        "2020-10-30",
        15,
        "f369bd71890134138c276eb31d03170a868c3d61cac7f97b2fa2b32221662e76",
    ),
    (
        "dax",
        "2017-04-19",
        15,
        "57dc6dffabba6ff4be80968296c3f84b17800bd191e5d6b65be2566cb593536c",
    ),
    (
        "dlm",
        "2018-01-12",
        6,
        "409a307cb7195bf71a57eb0ec34eb0c4288a4dac2d59c63385de2ea2dbc188d5",
    ),
];

#[test]
fn model_deferrals_keep_every_review_decision_and_exact_pinned_reason() -> TestResult {
    let policies = crate::overlay::embedded()?;
    let existing = || {
        model_deferrals().filter(|(_, _, format)| {
            matches!(
                format,
                DiagnosticFormat::ModelExcerpt | DiagnosticFormat::PinnedFirstSentence
            )
        })
    };
    assert_eq!(existing().count(), PINNED.len());
    for ((service, names, format), &(expected, version, count, digest)) in existing().zip(PINNED) {
        assert_eq!(service, expected);
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(format!(
            "../../.local/aws-models/models/{service}/service/{version}/{service}-{version}.json"
        ));
        let value = crate::model_source::read_value(&path)?;
        let original = policies
            .iter()
            .find(|policy| policy.service() == service)
            .ok_or_else(|| format!("review policy not found: {service}"))?;
        let mut policy = original.clone();
        add_diagnostics(&mut policy, &value, names, format)?;
        assert_parity(original, &policy, names, count, digest)?;
    }
    Ok(())
}

fn assert_parity(
    original: &ServiceOverlay,
    policy: &ServiceOverlay,
    names: &[&str],
    expected_count: usize,
    digest: &str,
) -> TestResult {
    assert_eq!(policy.operations().len(), original.operations().len());
    let mut reasons = Sha256::new();
    let mut count = 0;
    for (name, old) in original.operations() {
        let Some(entry) = policy.operations().get(name) else {
            return Err(format!("lost reviewed operation {name}").into());
        };
        let mut expected = old.clone();
        if names.binary_search(&name.as_str()).is_ok() {
            assert_eq!(old.class, Some(OverlayClass::Defer));
            assert_eq!(old.generation_blocker, None);
            assert_eq!(policy.origin_of(name), Origin::Hand);
            let reason = entry.defer_reason.as_deref().ok_or("missing reason")?;
            reasons.update(format!("{name}\t{reason}\n"));
            expected.defer_reason.clone_from(&entry.defer_reason);
            count += 1;
        }
        assert_eq!(entry, &expected, "review policy changed for {name}");
    }
    assert_eq!(count, expected_count);
    assert_eq!(
        reasons
            .finalize()
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect::<String>(),
        digest,
        "legacy diagnostic bytes changed for {}",
        policy.service()
    );
    Ok(())
}

#[test]
fn documentation_is_single_line_and_truncated_at_a_unicode_boundary() -> Result<(), regex::Error> {
    let tags = Regex::new(r"<[^>]*>")?;
    assert_eq!(
        excerpt(&tags, "<p>API <code>key</code>\nmetadata</p>").as_deref(),
        Some("API key metadata")
    );
    assert_eq!(excerpt(&tags, "<p>\n</p>"), None);
    let long_word = "é".repeat(EXCERPT_LIMIT);
    assert_eq!(
        excerpt(&tags, &long_word).as_deref(),
        Some(long_word.as_str())
    );
    assert_eq!(
        excerpt(&tags, &format!("{long_word}é")),
        Some(format!("{long_word}…"))
    );
    Ok(())
}

#[test]
fn df_first_sentence_keeps_tag_boundaries_and_stops_after_the_first_period()
-> Result<(), regex::Error> {
    let tags = Regex::new(r"<[^>]*>")?;
    assert_eq!(
        first_sentence(
            &tags,
            "<p>Reads<code>Name</code> values. They are optional.</p>"
        )
        .as_deref(),
        Some("Reads Name values.")
    );
    assert_eq!(first_sentence(&tags, "<p></p>"), None);
    assert_eq!(
        first_sentence(&tags, &"é".repeat(FIRST_SENTENCE_LIMIT + 1)),
        Some("é".repeat(FIRST_SENTENCE_LIMIT))
    );
    Ok(())
}

#[test]
fn qs_modeled_deferrals_match_legacy_bytes_without_changing_decisions() -> TestResult {
    let source = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../.local/aws-models");
    let values = crate::overlay::read_model_values(&source)?;
    let originals = crate::overlay::embedded()?;
    let mut recipes = std::collections::BTreeMap::<&str, Vec<(&[&str], DiagnosticFormat)>>::new();
    for (service, names, format) in model_deferrals().filter(|(_, _, format)| {
        matches!(
            format,
            DiagnosticFormat::RequiredSelectors | DiagnosticFormat::TagObservation
        )
    }) {
        assert!(
            names
                .windows(2)
                .all(|pair| matches!(pair, [left, right] if left < right))
        );
        recipes.entry(service).or_default().push((names, format));
    }
    let mut digest = Sha256::new();
    let mut count = 0;
    for (service, current_recipes) in &recipes {
        count +=
            check_service_deferrals(service, current_recipes, &values, &originals, &mut digest)?;
    }
    assert_eq!(count, 846);
    let actual = digest
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect::<String>();
    assert_eq!(
        actual,
        "3fd8469d2ffa7c38d03ded14b5d4f31e40d0a8b3e2188d030df90e97029ab838"
    );
    Ok(())
}

fn check_service_deferrals(
    service: &str,
    current_recipes: &[(&[&str], DiagnosticFormat)],
    values: &std::collections::BTreeMap<String, serde_json::Value>,
    originals: &[crate::overlay::ServiceOverlay],
    digest: &mut Sha256,
) -> TestResult<usize> {
    let value = values.get(service).ok_or("missing pinned model")?;
    let original = originals
        .iter()
        .find(|policy| policy.service() == service)
        .ok_or("missing reviewed policy")?;
    let mut policy = original.clone();
    for (names, format) in current_recipes {
        add_diagnostics(&mut policy, value, names, *format)?;
    }
    assert_eq!(policy.operations().len(), original.operations().len());
    let mut count = 0;
    for (name, old) in original.operations() {
        count += check_deferral(service, name, old, &policy, current_recipes, digest)?;
    }
    assert_eq!(
        count,
        current_recipes
            .iter()
            .map(|(names, _)| names.len())
            .sum::<usize>()
    );
    Ok(count)
}

fn check_deferral(
    service: &str,
    name: &crate::overlay::OperationName,
    old: &crate::overlay::OperationOverlay,
    policy: &crate::overlay::ServiceOverlay,
    current_recipes: &[(&[&str], DiagnosticFormat)],
    digest: &mut Sha256,
) -> TestResult<usize> {
    let entry = policy.operations().get(name).ok_or("missing operation")?;
    let mut expected = old.clone();
    if !current_recipes
        .iter()
        .any(|(names, _)| names.binary_search(&name.as_str()).is_ok())
    {
        assert_eq!(entry, &expected, "policy changed for {service}/{name}");
        return Ok(0);
    }
    assert_eq!(old.class, Some(OverlayClass::Defer), "{service}/{name}");
    assert_eq!(old.generation_blocker, None);
    assert_eq!(policy.origin_of(name), Origin::Hand);
    let reason = entry.defer_reason.as_deref().ok_or("missing reason")?;
    digest.update(format!("{service}\t{name}\t{reason}\n"));
    expected.defer_reason.clone_from(&entry.defer_reason);
    assert_eq!(entry, &expected, "policy changed for {service}/{name}");
    Ok(1)
}
