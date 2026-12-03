use crate::record::{FieldId, RecordError};

// Keep the public enum order independent from the explicit wire field IDs.
// This list expands to an ordinary enum and an exhaustive match.
macro_rules! catalog_keys {
    ($($key:ident => $field:literal),+ $(,)?) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        #[non_exhaustive]
        pub enum CatalogKey {
            $($key,)+
        }

        impl CatalogKey {
            fn number(self) -> u32 {
                match self {
                    $(Self::$key => $field,)+
                }
            }
        }
    };
}

catalog_keys! {
    Format => 1,
    ModelsCommit => 2,
    Services => 3,
    Name => 4,
    Protocols => 5,
    Operations => 6,
    Shapes => 7,
    Resources => 8,
    Kind => 9,
    Members => 10,
    Element => 11,
    MapKey => 12,
    MapValue => 13,
    Arn => 14,
    Flags => 15,
    Input => 16,
    Output => 17,
    ServiceShape => 18,
    SdkId => 19,
    EndpointPrefix => 20,
    ArnNamespace => 21,
    Sigv4Name => 22,
    ApiVersion => 23,
    Json10Payload => 24,
    Json11Payload => 25,
    CborPayload => 26,
    XmlNamespace => 27,
    PaginatedDefaults => 28,
    HttpMethod => 29,
    HttpUri => 30,
    HttpSuccess => 31,
    HostPrefix => 32,
    PaginatedInput => 33,
    PaginatedOutput => 34,
    PaginatedResult => 35,
    PaginatedLimit => 36,
    PaginatedPageSize => 37,
    Errors => 38,
    HttpChecksum => 39,
    JsonName => 40,
    MemberXmlName => 41,
    Ec2QueryName => 42,
    HttpLabel => 43,
    HttpQuery => 44,
    HttpQueryParams => 45,
    HttpHeader => 46,
    HttpPrefixHeaders => 47,
    HttpPayload => 48,
    HttpResponseCode => 49,
    MemberHostLabel => 50,
    XmlFlattened => 51,
    XmlAttribute => 52,
    MemberXmlNamespace => 53,
    TimestampFormat => 54,
    IdempotencyToken => 55,
    MediaType => 56,
    Sensitive => 57,
    ShapeXmlName => 58,
    ShapeXmlNamespace => 59,
    ShapeTimestampFormat => 60,
    ListMemberName => 61,
    MapKeyName => 62,
    MapValueName => 63,
    Sparse => 64,
    Streaming => 65,
    HttpError => 66,
    AwsQueryError => 67,
    ErrorRetryable => 68,
    MemberId => 69,
    MemberTarget => 70,
    MemberRequired => 71,
    FieldNames => 72,
    FieldNameOffsets => 73,
    XmlPrefix => 74,
    XmlUri => 75,
    AwsQueryStatus => 76,
    ErrorThrottling => 77,
    MemberXmlUri => 78,
    MemberXmlPrefix => 79,
    ShapeXmlPrefix => 80,
    ServiceVersion => 81,
    NoErrorWrapping => 82,
    AwsQueryCompatible => 83,
    CommonErrors => 84,
    PaginatorMaxPageSize => 85,
    ElementWire => 86,
    MapKeyWire => 87,
    MapValueWire => 88,
    ErrorKind => 89,
    RequestCompression => 90,
    DefaultValue => 91,
    ClientOptional => 92,
    S3UnwrappedXmlOutput => 93,
    ShapeOffsets => 94,
    EnumValues => 95,
    ValueConstraints => 96,
    References => 97,
    ArnReference => 98,
    ResourceOperations => 99,
    ResourceIdentifiers => 100,
}

impl CatalogKey {
    pub fn field(self) -> Result<FieldId, RecordError> {
        FieldId::new(self.number())
    }
}

pub const SHAPE_KINDS: [&str; 23] = [
    "blob",
    "boolean",
    "string",
    "byte",
    "short",
    "integer",
    "long",
    "float",
    "double",
    "bigInteger",
    "bigDecimal",
    "timestamp",
    "document",
    "unit",
    "structure",
    "union",
    "list",
    "map",
    "enum",
    "intEnum",
    "service",
    "operation",
    "resource",
];
pub fn kind_code(name: &str) -> Option<usize> {
    SHAPE_KINDS.iter().position(|kind| *kind == name)
}
