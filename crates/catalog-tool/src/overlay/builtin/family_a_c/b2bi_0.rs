use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "CreateCapability",
            deferred_missing_binding(
                &["name", "type", "configuration"],
                "Instantiates a capability based on the specified parameters. A trading capability contains the information required to transform incoming EDI documents into JSON or XML outputs.",
            ),
        ),
        (
            "CreatePartnership",
            deferred_missing_binding(
                &["profileId", "name", "email", "capabilities"],
                "Creates a partnership between a customer and a trading partner, based on the supplied parameters. A partnership represents the connection between you and your trading partner. It ties together a profile and one or more trading…",
            ),
        ),
        (
            "CreateProfile",
            deferred_missing_binding(
                &["name", "phone", "businessName", "logging"],
                "Creates a customer profile. You can have up to five customer profiles, each representing a distinct private network. A profile is the mechanism used to create the concept of a private network.",
            ),
        ),
        (
            "CreateStarterMappingTemplate",
            deferred_missing_binding(
                &["mappingType", "templateDetails"],
                "Amazon Web Services B2B Data Interchange uses a mapping template in JSONata or XSLT format to transform a customer input file into a JSON or XML file that can be converted to EDI. If you provide a sample EDI file with the same…",
            ),
        ),
        (
            "CreateTransformer",
            deferred_missing_binding(
                &["name"],
                "Creates a transformer. Amazon Web Services B2B Data Interchange currently supports two scenarios: Inbound EDI : the Amazon Web Services customer receives an EDI file from their trading partner. Amazon Web Services B2B Data…",
            ),
        ),
        (
            "DeleteCapability",
            deferred_missing_binding(
                &["capabilityId"],
                "Deletes the specified capability. A trading capability contains the information required to transform incoming EDI documents into JSON or XML outputs.",
            ),
        ),
        (
            "DeletePartnership",
            deferred_missing_binding(
                &["partnershipId"],
                "Deletes the specified partnership. A partnership represents the connection between you and your trading partner. It ties together a profile and one or more trading capabilities.",
            ),
        ),
        (
            "DeleteProfile",
            deferred_missing_binding(
                &["profileId"],
                "Deletes the specified profile. A profile is the mechanism used to create the concept of a private network.",
            ),
        ),
        (
            "DeleteTransformer",
            deferred_missing_binding(
                &["transformerId"],
                "Deletes the specified transformer. A transformer can take an EDI file as input and transform it into a JSON-or XML-formatted document. Alternatively, a transformer can take a JSON-or XML-formatted document as input and transform…",
            ),
        ),
        (
            "GenerateMapping",
            deferred_missing_binding(
                &["inputFileContent", "outputFileContent", "mappingType"],
                "Takes sample input and output documents and uses Amazon Bedrock to generate a mapping automatically. Depending on the accuracy and other factors, you can then edit the mapping for your needs. Before you can use the AI-assisted…",
            ),
        ),
        (
            "GetCapability",
            deferred_missing_binding(
                &["capabilityId"],
                "Retrieves the details for the specified capability. A trading capability contains the information required to transform incoming EDI documents into JSON or XML outputs.",
            ),
        ),
        (
            "GetPartnership",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("partnershipId")?,
                    Binding::From {
                        operation: name("ListPartnerships")?,
                        path: path("partnershipId")?,
                    },
                )]
                .into_iter()
                .collect(),
                queryable: vec![path("partnershipId")?],
                exclude_response_members: vec![path("email")?, path("phone")?],
                ..read(
                    "$",
                    Identity::Key(vec![path("partnershipId")?]),
                    Scope::Region,
                    Paginator::None,
                )?
            },
        ),
        (
            "GetProfile",
            OperationOverlay {
                class: Some(OverlayClass::Expand),
                bind: [(
                    path("profileId")?,
                    Binding::From {
                        operation: name("ListProfiles")?,
                        path: path("profileId")?,
                    },
                )]
                .into_iter()
                .collect(),
                queryable: vec![path("profileId")?],
                exclude_response_members: vec![path("email")?, path("phone")?],
                ..read(
                    "$",
                    Identity::Key(vec![path("profileId")?]),
                    Scope::Region,
                    Paginator::None,
                )?
            },
        ),
        ("GetTransformer", denied(DenyReason::Content)),
        (
            "GetTransformerJob",
            deferred_missing_binding(
                &["transformerJobId", "transformerId"],
                "Returns the details of the transformer run, based on the Transformer job ID. If 30 days have elapsed since your transformer job was started, the system deletes it. So, if you run GetTransformerJob and supply a transformerId and…",
            ),
        ),
        (
            "ListCapabilities",
            OperationOverlay {
                queryable: vec![path("capabilityId")?],
                ..read(
                    "capabilities",
                    Identity::Key(vec![path("capabilityId")?]),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "ListPartnerships",
            OperationOverlay {
                queryable: vec![path("partnershipId")?],
                ..read(
                    "partnerships",
                    Identity::Key(vec![path("partnershipId")?]),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
    ])
}

pub(super) fn part_1() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        (
            "ListProfiles",
            OperationOverlay {
                queryable: vec![path("profileId")?],
                ..read(
                    "profiles",
                    Identity::Key(vec![path("profileId")?]),
                    Scope::Region,
                    token("nextToken", "nextToken")?,
                )?
            },
        ),
        (
            "ListTagsForResource",
            deferred_missing_binding(
                &["ResourceARN"],
                "Lists all of the tags associated with the Amazon Resource Name (ARN) that you specify. The resource can be a capability, partnership, profile, or transformer.",
            ),
        ),
        ("ListTransformers", denied(DenyReason::Content)),
        (
            "StartTransformerJob",
            deferred_missing_binding(
                &["inputFile", "outputLocation", "transformerId"],
                "Runs a job, using a transformer, to parse input EDI (electronic data interchange) file into the output structures used by Amazon Web Services B2B Data Interchange. If you only want to transform EDI (electronic data interchange)…",
            ),
        ),
        (
            "TagResource",
            deferred_missing_binding(
                &["ResourceARN", "Tags"],
                "Attaches a key-value pair to a resource, as identified by its Amazon Resource Name (ARN). Resources are capability, partnership, profile, transformers and other entities. There is no response returned from this call.",
            ),
        ),
        (
            "TestConversion",
            deferred_missing_binding(
                &["source", "target"],
                "This operation mimics the latter half of a typical Outbound EDI request. It takes an input JSON/XML in the B2Bi shape as input, converts it to an X12 EDI string, and return that string.",
            ),
        ),
        (
            "TestMapping",
            deferred_missing_binding(
                &["inputFileContent", "mappingTemplate", "fileFormat"],
                "Maps the input file according to the provided template file. The API call downloads the file contents from the Amazon S3 location, and passes the contents in as a string, to the inputFileContent parameter.",
            ),
        ),
        (
            "TestParsing",
            deferred_missing_binding(
                &["inputFile", "fileFormat", "ediType"],
                "Parses the input EDI (electronic data interchange) file. The input file has a file size limit of 250 KB.",
            ),
        ),
        (
            "UntagResource",
            deferred_missing_binding(
                &["ResourceARN", "TagKeys"],
                "Detaches a key-value pair from the specified resource, as identified by its Amazon Resource Name (ARN). Resources are capability, partnership, profile, transformers and other entities.",
            ),
        ),
        (
            "UpdateCapability",
            deferred_missing_binding(
                &["capabilityId"],
                "Updates some of the parameters for a capability, based on the specified parameters. A trading capability contains the information required to transform incoming EDI documents into JSON or XML outputs.",
            ),
        ),
        (
            "UpdatePartnership",
            deferred_missing_binding(
                &["partnershipId"],
                "Updates some of the parameters for a partnership between a customer and trading partner. A partnership represents the connection between you and your trading partner. It ties together a profile and one or more trading…",
            ),
        ),
        (
            "UpdateProfile",
            deferred_missing_binding(
                &["profileId"],
                "Updates the specified parameters for a profile. A profile is the mechanism used to create the concept of a private network.",
            ),
        ),
        (
            "UpdateTransformer",
            deferred_missing_binding(
                &["transformerId"],
                "Updates the specified parameters for a transformer. A transformer can take an EDI file as input and transform it into a JSON-or XML-formatted document. Alternatively, a transformer can take a JSON-or XML-formatted document as…",
            ),
        ),
    ])
}
