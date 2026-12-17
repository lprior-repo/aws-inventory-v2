const JSON10_MODEL: &str = r#"{"shapes":{
"g10#Json10Service":{"type":"service","version":"2020-01-01","traits":{"aws.protocols#awsJson1_0":{},"aws.auth#sigv4":{"name":"json10"}}},
"g10#PutThing":{"type":"operation","input":{"target":"g10#Input"},"output":{"target":"g10#Output"}},
"g10#Input":{"type":"structure","members":{
"Body":{"target":"smithy.api#String","traits":{"smithy.api#required":{}}},
"Count":{"target":"smithy.api#Integer","traits":{"smithy.api#required":{}}}
}},
"g10#Output":{"type":"structure","members":{
"Echo":{"target":"smithy.api#String","traits":{"smithy.api#required":{}}}
}}
}}"#;

const JSON11_MODEL: &str = r#"{"shapes":{
"g11#Json11Service":{"type":"service","version":"2020-01-01","traits":{"aws.protocols#awsJson1_1":{},"aws.auth#sigv4":{"name":"json11"}}},
"g11#PutThing":{"type":"operation","input":{"target":"g11#Input"},"output":{"target":"g11#Output"}},
"g11#Input":{"type":"structure","members":{
"Body":{"target":"smithy.api#String","traits":{"smithy.api#required":{}}},
"Count":{"target":"smithy.api#Integer","traits":{"smithy.api#required":{}}}
}},
"g11#Output":{"type":"structure","members":{
"Echo":{"target":"smithy.api#String","traits":{"smithy.api#required":{}}}
}}
}}"#;

const REST_JSON_MODEL: &str = r#"{"shapes":{
"rj#RestJsonService":{"type":"service","version":"2020-01-01","traits":{"aws.protocols#restJson1":{},"aws.auth#sigv4":{"name":"restjson"}}},
"rj#PutThing":{"type":"operation","input":{"target":"rj#Input"},"output":{"target":"rj#Output"},"traits":{"smithy.api#http":{"method":"POST","uri":"/items"}}},
"rj#Input":{"type":"structure","members":{
"Body":{"target":"smithy.api#String","traits":{"smithy.api#required":{}}},
"Count":{"target":"smithy.api#Integer","traits":{"smithy.api#required":{}}}
}},
"rj#Output":{"type":"structure","members":{
"Echo":{"target":"smithy.api#String","traits":{"smithy.api#required":{}}}
}}
}}"#;

const REST_XML_MODEL: &str = r#"{"shapes":{
"rx#RestXmlService":{"type":"service","version":"2020-01-01","traits":{"aws.protocols#restXml":{},"aws.auth#sigv4":{"name":"restxml"}}},
"rx#PutThing":{"type":"operation","input":{"target":"rx#Input"},"output":{"target":"rx#Output"},"traits":{"smithy.api#http":{"method":"POST","uri":"/items"}}},
"rx#Input":{"type":"structure","members":{
"Body":{"target":"smithy.api#String","traits":{"smithy.api#required":{}}},
"Count":{"target":"smithy.api#Integer","traits":{"smithy.api#required":{}}}
}},
"rx#Output":{"type":"structure","members":{
"Echo":{"target":"smithy.api#String","traits":{"smithy.api#required":{}}}
}}
}}"#;

const CBOR_MODEL: &str = r#"{"shapes":{
"cb#GoldenCbor":{"type":"service","version":"2020-01-01","traits":{"smithy.protocols#rpcv2Cbor":{},"aws.auth#sigv4":{"name":"cbor"}}},
"cb#PutThing":{"type":"operation","input":{"target":"cb#Input"},"output":{"target":"cb#Output"}},
"cb#Input":{"type":"structure","members":{
"Body":{"target":"smithy.api#String","traits":{"smithy.api#required":{}}},
"Count":{"target":"smithy.api#Integer","traits":{"smithy.api#required":{}}}
}},
"cb#Output":{"type":"structure","members":{
"Echo":{"target":"smithy.api#String","traits":{"smithy.api#required":{}}}
}}
}}"#;

const QUERY_MODEL: &str = r#"{"shapes":{
"aq#QueryService":{"type":"service","version":"2020-01-01","traits":{"aws.protocols#awsQuery":{},"aws.auth#sigv4":{"name":"awsquery"}}},
"aq#PutThing":{"type":"operation","input":{"target":"aq#Input"},"output":{"target":"aq#Output"}},
"aq#Input":{"type":"structure","members":{
"Body":{"target":"smithy.api#String","traits":{"smithy.api#required":{}}},
"Count":{"target":"smithy.api#Integer","traits":{"smithy.api#required":{}}}
}},
"aq#Output":{"type":"structure","members":{
"Echo":{"target":"smithy.api#String","traits":{"smithy.api#required":{}}}
}}
}}"#;

const EC2_MODEL: &str = r#"{"shapes":{
"eq#Ec2Service":{"type":"service","version":"2020-01-01","traits":{"aws.protocols#ec2Query":{},"aws.auth#sigv4":{"name":"ec2query"}}},
"eq#PutThing":{"type":"operation","input":{"target":"eq#Input"},"output":{"target":"eq#Output"}},
"eq#Input":{"type":"structure","members":{
"body":{"target":"smithy.api#String","traits":{"smithy.api#required":{}}},
"count":{"target":"smithy.api#Integer","traits":{"smithy.api#required":{}}}
}},
"eq#Output":{"type":"structure","members":{
"Echo":{"target":"smithy.api#String","traits":{"smithy.api#required":{}}}
}}
}}"#;

const ABSENT_MODEL: &str = r#"{"shapes":{
"ab#AbsentService":{"type":"service","version":"2020-01-01","traits":{"aws.protocols#restJson1":{},"aws.auth#sigv4":{"name":"absent"}}},
"ab#PutThing":{"type":"operation","input":{"target":"ab#Input"},"output":{"target":"ab#Output"},"traits":{"smithy.api#http":{"method":"GET","uri":"/items/{Name}?tag=fixed"}}},
"ab#Input":{"type":"structure","members":{
"Name":{"target":"smithy.api#String","traits":{"smithy.api#required":{},"smithy.api#httpLabel":{}}},
"Limit":{"target":"smithy.api#Integer","traits":{"smithy.api#required":{},"smithy.api#httpQuery":"limit"}},
"Trace":{"target":"smithy.api#String","traits":{"smithy.api#required":{},"smithy.api#httpHeader":"X-Trace"}}
}},
"ab#Output":{"type":"structure","members":{
"Echo":{"target":"smithy.api#String","traits":{"smithy.api#required":{}}}
}}
}}"#;

pub(super) const GOLDEN_MODELS: [(&str, &str); 8] = [
    ("goldenjson10", JSON10_MODEL),
    ("goldenjson11", JSON11_MODEL),
    ("goldenrestjson", REST_JSON_MODEL),
    ("goldenrestxml", REST_XML_MODEL),
    ("goldencbor", CBOR_MODEL),
    ("goldenquery", QUERY_MODEL),
    ("goldenec2", EC2_MODEL),
    ("goldenabsent", ABSENT_MODEL),
];
