use super::support::*;

pub(super) fn part_0() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        reviewed_missing_binding(
            "CreateCapability",
            &["name", "type", "configuration"],
            "Instantiates a capability based on the specified parameters. A trading capability contains the information required to transform incoming EDI documents into JSON or XML outputs.",
        ),
        reviewed_missing_binding(
            "CreatePartnership",
            &["profileId", "name", "email", "capabilities"],
            "Creates a partnership between a customer and a trading partner, based on the supplied parameters. A partnership represents the connection between you and your trading partner. It ties together a profile and one or more trading…",
        ),
        reviewed_missing_binding(
            "CreateProfile",
            &["name", "phone", "businessName", "logging"],
            "Creates a customer profile. You can have up to five customer profiles, each representing a distinct private network. A profile is the mechanism used to create the concept of a private network.",
        ),
        reviewed_missing_binding(
            "CreateStarterMappingTemplate",
            &["mappingType", "templateDetails"],
            "Amazon Web Services B2B Data Interchange uses a mapping template in JSONata or XSLT format to transform a customer input file into a JSON or XML file that can be converted to EDI. If you provide a sample EDI file with the same…",
        ),
        reviewed_missing_binding(
            "CreateTransformer",
            &["name"],
            "Creates a transformer. Amazon Web Services B2B Data Interchange currently supports two scenarios: Inbound EDI : the Amazon Web Services customer receives an EDI file from their trading partner. Amazon Web Services B2B Data…",
        ),
        reviewed_missing_binding(
            "DeleteCapability",
            &["capabilityId"],
            "Deletes the specified capability. A trading capability contains the information required to transform incoming EDI documents into JSON or XML outputs.",
        ),
        reviewed_missing_binding(
            "DeletePartnership",
            &["partnershipId"],
            "Deletes the specified partnership. A partnership represents the connection between you and your trading partner. It ties together a profile and one or more trading capabilities.",
        ),
        reviewed_missing_binding(
            "DeleteProfile",
            &["profileId"],
            "Deletes the specified profile. A profile is the mechanism used to create the concept of a private network.",
        ),
        reviewed_missing_binding(
            "DeleteTransformer",
            &["transformerId"],
            "Deletes the specified transformer. A transformer can take an EDI file as input and transform it into a JSON-or XML-formatted document. Alternatively, a transformer can take a JSON-or XML-formatted document as input and transform…",
        ),
        reviewed_missing_binding(
            "GenerateMapping",
            &["inputFileContent", "outputFileContent", "mappingType"],
            "Takes sample input and output documents and uses Amazon Bedrock to generate a mapping automatically. Depending on the accuracy and other factors, you can then edit the mapping for your needs. Before you can use the AI-assisted…",
        ),
        reviewed_missing_binding(
            "GetCapability",
            &["capabilityId"],
            "Retrieves the details for the specified capability. A trading capability contains the information required to transform incoming EDI documents into JSON or XML outputs.",
        ),
        (
            "GetPartnership",
            get_contact_redacted("partnershipId", "ListPartnerships")?,
        ),
        (
            "GetProfile",
            get_contact_redacted("profileId", "ListProfiles")?,
        ),
        ("GetTransformer", denied(DenyReason::Content)),
        reviewed_missing_binding(
            "GetTransformerJob",
            &["transformerJobId", "transformerId"],
            "Returns the details of the transformer run, based on the Transformer job ID. If 30 days have elapsed since your transformer job was started, the system deletes it. So, if you run GetTransformerJob and supply a transformerId and…",
        ),
        (
            "ListCapabilities",
            list_keyed_items("capabilityId", "capabilities")?,
        ),
        (
            "ListPartnerships",
            list_keyed_items("partnershipId", "partnerships")?,
        ),
    ])
}

pub(super) fn part_1() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    Ok(vec![
        ("ListProfiles", list_keyed_items("profileId", "profiles")?),
        reviewed_missing_binding(
            "ListTagsForResource",
            &["ResourceARN"],
            "Lists all of the tags associated with the Amazon Resource Name (ARN) that you specify. The resource can be a capability, partnership, profile, or transformer.",
        ),
        ("ListTransformers", denied(DenyReason::Content)),
        reviewed_missing_binding(
            "StartTransformerJob",
            &["inputFile", "outputLocation", "transformerId"],
            "Runs a job, using a transformer, to parse input EDI (electronic data interchange) file into the output structures used by Amazon Web Services B2B Data Interchange. If you only want to transform EDI (electronic data interchange)…",
        ),
        reviewed_missing_binding(
            "TagResource",
            &["ResourceARN", "Tags"],
            "Attaches a key-value pair to a resource, as identified by its Amazon Resource Name (ARN). Resources are capability, partnership, profile, transformers and other entities. There is no response returned from this call.",
        ),
        reviewed_missing_binding(
            "TestConversion",
            &["source", "target"],
            "This operation mimics the latter half of a typical Outbound EDI request. It takes an input JSON/XML in the B2Bi shape as input, converts it to an X12 EDI string, and return that string.",
        ),
        reviewed_missing_binding(
            "TestMapping",
            &["inputFileContent", "mappingTemplate", "fileFormat"],
            "Maps the input file according to the provided template file. The API call downloads the file contents from the Amazon S3 location, and passes the contents in as a string, to the inputFileContent parameter.",
        ),
        reviewed_missing_binding(
            "TestParsing",
            &["inputFile", "fileFormat", "ediType"],
            "Parses the input EDI (electronic data interchange) file. The input file has a file size limit of 250 KB.",
        ),
        reviewed_missing_binding(
            "UntagResource",
            &["ResourceARN", "TagKeys"],
            "Detaches a key-value pair from the specified resource, as identified by its Amazon Resource Name (ARN). Resources are capability, partnership, profile, transformers and other entities.",
        ),
        reviewed_missing_binding(
            "UpdateCapability",
            &["capabilityId"],
            "Updates some of the parameters for a capability, based on the specified parameters. A trading capability contains the information required to transform incoming EDI documents into JSON or XML outputs.",
        ),
        reviewed_missing_binding(
            "UpdatePartnership",
            &["partnershipId"],
            "Updates some of the parameters for a partnership between a customer and trading partner. A partnership represents the connection between you and your trading partner. It ties together a profile and one or more trading…",
        ),
        reviewed_missing_binding(
            "UpdateProfile",
            &["profileId"],
            "Updates the specified parameters for a profile. A profile is the mechanism used to create the concept of a private network.",
        ),
        reviewed_missing_binding(
            "UpdateTransformer",
            &["transformerId"],
            "Updates the specified parameters for a transformer. A transformer can take an EDI file as input and transform it into a JSON-or XML-formatted document. Alternatively, a transformer can take a JSON-or XML-formatted document as…",
        ),
    ])
}

fn get_contact_redacted(key: &str, parent: &str) -> Result<OperationOverlay, NameError> {
    Ok(OperationOverlay {
        class: Some(OverlayClass::Expand),
        bind: [(
            path(key)?,
            Binding::From {
                operation: name(parent)?,
                path: path(key)?,
            },
        )]
        .into_iter()
        .collect(),
        queryable: vec![path(key)?],
        exclude_response_members: vec![path("email")?, path("phone")?],
        ..read(
            "$",
            Identity::Key(vec![path(key)?]),
            Scope::Region,
            Paginator::None,
        )?
    })
}

fn list_keyed_items(key: &str, items: &str) -> Result<OperationOverlay, NameError> {
    Ok(OperationOverlay {
        queryable: vec![path(key)?],
        ..read(
            items,
            Identity::Key(vec![path(key)?]),
            Scope::Region,
            token("nextToken", "nextToken")?,
        )?
    })
}
