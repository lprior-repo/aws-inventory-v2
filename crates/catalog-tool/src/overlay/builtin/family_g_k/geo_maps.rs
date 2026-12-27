reviewed_service! {
    "geo-maps", vec![];
    defer "Map glyphs, sprites, static images, styles and tiles are billed data-plane products, not account resource enumeration; none is callable." => [];
    Paid => [GetGlyphs GetSprites GetStaticMap GetStyleDescriptor GetTile];
}
