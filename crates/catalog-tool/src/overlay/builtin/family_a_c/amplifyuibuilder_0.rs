service_policy! { "amplifyuibuilder";
    calls plans [
        ("ExportComponents", deferred("Exported component code duplicates entities enumerated by ListComponents and is not a separate resource collection.")),
        ("ExportForms", deferred("Exported form code duplicates entities enumerated by ListForms and is not a separate resource collection.")),
        ("ExportThemes", deferred("Exported theme code duplicates entities enumerated by ListThemes and is not a separate resource collection.")),
    ]
    model [
        CreateComponent, CreateForm, CreateTheme, DeleteComponent, DeleteForm, DeleteTheme,
        ExchangeCodeForToken, GetCodegenJob, GetComponent, GetForm, GetMetadata, GetTheme,
        ListCodegenJobs, ListComponents, ListForms, ListTagsForResource, ListThemes, PutMetadataFlag,
        RefreshToken, StartCodegenJob, TagResource, UntagResource, UpdateComponent, UpdateForm,
        UpdateTheme,
    ]
}
