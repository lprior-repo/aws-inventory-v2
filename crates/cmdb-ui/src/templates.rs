use makepad_widgets::*;

script_mod! {
    use mod.prelude.widgets.*
    use mod.widgets.*

    // App palette: one role-named entry per colour the DSL uses. Change a value here and
    // every screen that paints that role follows. Read as mod.tokens.<name>.
    mod.tokens = {
        // surfaces
        bg: #071522
        surface: #0b1d2b
        surface_raised: #x122e3d
        surface_hover: #244150
        surface_selected: #245d69
        surface_muted: #56717d
        scrim: #0000008c
        transparent: #00000000
        // lines
        border: #25414d
        border_strong: #315968
        border_subtle: #0b1d29
        border_hover: #9fc3cb
        // text
        text_strong: #ffffff
        text: #eaf5f5
        text_secondary: #c1d0dc
        text_muted: #a6b8c8
        text_subtle: #8ca4ad
        text_faint: #78919a
        text_link: #67d7c9
        text_bright: #d8e3e8
        // intent
        accent: #55d9cb
        accent_strong: #71dcdb
        selection: #42d6c4
        warning: #e6c48f
        info: #9acaff
        success: #a4e3dc
        danger: #ff7a90
        // service hues
        hue_1: #55d9cb
        hue_2: #f0b429
        hue_3: #c792ea
        hue_4: #ff7a90
        hue_5: #7bd88f
        hue_6: #ffa261
        hue_7: #9aa7ff
        hue_neutral: #7d8696
    }

    // Inventory controls use a flat face. A single distance evaluation preserves
    // their rounded border and animated states at desktop scale.
    let InventoryButton = ButtonFlatter{
        draw_bg +: {
            pixel: fn() {
                let half_size = self.rect_size * 0.5
                let radius = min(self.border_radius, min(half_size.x, half_size.y))
                let q = abs(self.pos * self.rect_size - half_size) - half_size + vec2(radius)
                let distance = length(max(q, vec2(0.0))) + min(max(q.x, q.y), 0.0) - radius
                let aa = max(abs(dFdx(distance)) + abs(dFdy(distance)), 0.001)
                let coverage = clamp(0.5 - distance / aa, 0.0, 1.0)
                let interior = clamp(0.5 - (distance + self.border_size) / aa, 0.0, 1.0)
                let base_fill = Pal.premul(self.color)
                    .mix(Pal.premul(self.color_focus), self.focus)
                    .mix(Pal.premul(self.color_hover), self.hover)
                    .mix(Pal.premul(self.color_down), self.down)
                    .mix(Pal.premul(self.color_disabled), self.disabled)
                // Hover light: white at 6% alpha at the top edge, fading to nothing at 60% height.
                let sheen = vec4(1.0) * (0.06 * self.hover * (1.0 - clamp(self.pos.y / 0.6, 0.0, 1.0)))
                let fill = sheen + base_fill * (1.0 - sheen.w)
                let border = Pal.premul(self.border_color)
                    .mix(Pal.premul(self.border_color_focus), self.focus)
                    .mix(Pal.premul(self.border_color_hover), self.hover)
                    .mix(Pal.premul(self.border_color_down), self.down)
                    .mix(Pal.premul(self.border_color_disabled), self.disabled)
                // Focus: a 1px brighter ring drawn inside the border, so the quad and the text never move.
                let ring = clamp(0.5 - abs(distance + 1.5) / aa, 0.0, 1.0) * self.focus
                let ring_colour = Pal.premul(mix(self.border_color_focus, vec4(1.0), 0.35)) * 0.7
                let body = fill * interior + border * (coverage - interior)
                return body + ring_colour * ring * interior * (1.0 - body.w)
            }
            border_color_focus: theme.color_focus
        }
        draw_text +: {
            color_disabled: theme.color_text_meta
        }
    }

    mod.widgets.SectionLabel = Label{
        height: Fit
        draw_text.color: mod.tokens.text_muted
        draw_text.text_style: theme.font_bold{font_size: theme.type_label_s_size}
    }

    mod.widgets.ColumnHead = Label{
        height: Fit
        draw_text.color: mod.tokens.text_muted
        draw_text.text_style: theme.font_bold{font_size: theme.type_label_s_size}
    }

    // Sortable column headings: the column-head type on a flat button. The active
    // column shows its direction as a caret icon after the label (see table/sort.rs
    // and app/actions.rs): a transparent colour hides it on inactive columns, and
    // `rotation_angle` turns the down caret to point up. A header draws no box at all, not even the
    // keyboard focus ring: focus shows as text.
    mod.widgets.ColumnSort = InventoryButton{
        height: Fit
        margin: 0
        padding: Inset{left: 0 right: 0 top: 0 bottom: 0}
        align: Align{x: 0.0 y: 0.5}
        label_align: Align{x: 0.0 y: 0.5}
        icon_end_walk: Walk{width: 12.0 height: 12.0 margin: Inset{left: 5}}
        draw_bg +: {
            pixel: fn() {
                return vec4(0.0)
            }
        }
        draw_icon_end +: {
            svg: crate_resource("self:resources/icons/caret_down.svg")
            // Hidden by a transparent colour. Opacity is not used: the button's
            // disabled animator sets icon opacity to 1.0 at startup.
            color: mod.tokens.transparent
            rotation_angle: instance(0.0)
            transform_svg_point: fn(pos: vec2) -> vec2 {
                // Turns the caret about its own centre, as the icon-rotated preset does.
                let center = self.rect_size * 0.5
                let scaled = pos - center
                let cs = cos(self.rotation_angle)
                let sn = sin(self.rotation_angle)
                return vec2(scaled.x * cs - scaled.y * sn, scaled.x * sn + scaled.y * cs) + center
            }
        }
        draw_text +: {
            color: mod.tokens.text_muted
            color_hover: mod.tokens.text
            color_down: mod.tokens.text_strong
            color_focus: mod.tokens.text
            text_style: theme.font_bold{font_size: theme.type_label_s_size}
        }
    }

    // App icons: 16px single-colour SVGs from resources/icons, inked in the muted
    // token. Each named preset is an Icon, so it sizes to its walk and draws
    // through the same SVG path as the built-in icon set.
    mod.widgets.AppIcon = mod.widgets.Icon{
        icon_walk: Walk{width: 16.0 height: 16.0}
        draw_icon +: {color: mod.tokens.text_muted}
    }
    mod.widgets.IconSearch = mod.widgets.AppIcon{
        draw_icon +: {svg: crate_resource("self:resources/icons/search.svg")}
    }
    mod.widgets.IconCube = mod.widgets.AppIcon{
        draw_icon +: {svg: crate_resource("self:resources/icons/cube.svg")}
    }
    mod.widgets.IconBolt = mod.widgets.AppIcon{
        draw_icon +: {svg: crate_resource("self:resources/icons/bolt.svg")}
    }
    mod.widgets.IconPin = mod.widgets.AppIcon{
        draw_icon +: {svg: crate_resource("self:resources/icons/pin.svg")}
    }
    mod.widgets.IconStack = mod.widgets.AppIcon{
        draw_icon +: {svg: crate_resource("self:resources/icons/stack.svg")}
    }
    mod.widgets.IconGrid = mod.widgets.AppIcon{
        draw_icon +: {svg: crate_resource("self:resources/icons/grid.svg")}
    }
    mod.widgets.IconTag = mod.widgets.AppIcon{
        draw_icon +: {svg: crate_resource("self:resources/icons/tag.svg")}
    }
    mod.widgets.IconUnlink = mod.widgets.AppIcon{
        draw_icon +: {svg: crate_resource("self:resources/icons/unlink.svg")}
    }
    mod.widgets.FieldKey = Label{
        height: Fit
        draw_text.color: mod.tokens.text_muted
        draw_text.text_style: theme.font_bold{font_size: theme.type_label_s_size}
    }

    mod.widgets.FieldValue = Label{
        width: Fill height: Fit
        max_lines: 1
        text_overflow: Ellipsis
        draw_text.color: theme.color_text
        draw_text.text_style: theme.font_code
    }

    // Detail values that act as filters. Their text starts on the same column as
    // the FieldKey/FieldValue labels (Label padding is 3) and ellipsizes inside
    // the inspector instead of running past its edge.
    mod.widgets.DetailLink = InventoryButton{
        width: Fill height: 22
        margin: 0
        align: Align{x: 0.0 y: 0.5}
        label_align: Align{x: 0.0 y: 0.5}
        padding: Inset{left: 3 right: 3 top: 0 bottom: 0}
        draw_text +: {
            max_lines: 1
            text_overflow: Ellipsis
            color: mod.tokens.accent
            color_hover: theme.color_white
            color_down: theme.color_white
            text_style +: {font_size: theme.font_size_p}
        }
    }

    mod.widgets.InspectorAction = InventoryButton{
        width: Fit height: 26
        padding: Inset{left: 10 right: 10 top: 0 bottom: 0}
        align: Align{x: 0.5 y: 0.5}
        draw_bg +: {
            color: mod.tokens.surface_raised
            color_hover: mod.tokens.surface_hover
            color_down: mod.tokens.surface_selected
            border_color: mod.tokens.border
            border_color_hover: mod.tokens.selection
            border_color_down: mod.tokens.accent
            border_radius: theme.radius_s
        }
        draw_text +: {
            color: mod.tokens.text_secondary
            color_hover: mod.tokens.text
            color_down: mod.tokens.text_strong
            text_style +: {font_size: theme.font_size_p}
        }
    }

    mod.widgets.RailMark = SolidView{
        width: 3 height: 18
        visible: false
        draw_bg.color: mod.tokens.selection
    }

    // Rail facet chips fill their row exactly (no vertical margin, which used to
    // push the bottom border out of the 26px row) and ellipsize long values.
    mod.widgets.FilterChip = InventoryButton{
        width: Fill height: 26
        margin: 0
        align: Align{x: 0.0 y: 0.5}
        label_align: Align{x: 0.0 y: 0.5}
        padding: Inset{left: 7 right: 6 top: 0 bottom: 0}
        draw_text +: {
            max_lines: 1
            text_overflow: Ellipsis
            color: mod.tokens.text_secondary
            color_hover: theme.color_white
            color_down: theme.color_white
            text_style +: {font_size: theme.font_size_p}
        }
        draw_bg +: {
            color: mod.tokens.surface
            color_hover: mod.tokens.surface_raised
            color_focus: mod.tokens.surface
            color_down: mod.tokens.surface_hover
            color_empty: mod.tokens.surface
            border_color: mod.tokens.border_subtle
            border_color_hover: mod.tokens.border_strong
            border_color_focus: mod.tokens.accent
            border_color_empty: mod.tokens.border
            border_radius: 6
        }
    }

    // A checkbox whose mark box reads clearly on the dark rail in both states.
    mod.widgets.RailCheck = CheckBoxFlat{
        width: Fill height: 26
        padding: Inset{left: 2 right: 2 top: 0 bottom: 0}
        align: Align{x: 0.0 y: 0.5}
        label_walk: Walk{width: Fit height: Fit margin: Inset{left: 23}}
        draw_bg +: {
            size: 15.0
            border_size: 1.0
            border_radius: 3.0
            color: mod.tokens.surface
            color_hover: mod.tokens.surface_raised
            color_down: mod.tokens.surface_hover
            color_active: mod.tokens.surface_hover
            color_focus: mod.tokens.surface
            border_color: mod.tokens.border_hover
            border_color_hover: mod.tokens.border_hover
            border_color_down: mod.tokens.accent
            border_color_active: mod.tokens.accent
            border_color_focus: mod.tokens.accent
            mark_color_active: mod.tokens.text
            mark_color_active_hover: mod.tokens.text_strong
            mark_color_focus: mod.tokens.text
            mark_color_disabled: theme.color_text_meta
            border_color_disabled: theme.color_u_3
        }
        draw_text +: {
            color: theme.color_text
            color_disabled: theme.color_text_meta
            text_style +: {font_size: theme.font_size_p}
        }
    }

    mod.widgets.FilterInput = TextInput{
        width: Fill height: 32
        padding: Inset{left: 9 right: 8 top: 6 bottom: 0}
        label_align: Align{y: 0.5}
        draw_bg +: {
            color: mod.tokens.surface
            color_hover: mod.tokens.surface_raised
            color_focus: mod.tokens.surface
            color_empty: mod.tokens.surface
            border_color: mod.tokens.border
            border_color_hover: mod.tokens.border_strong
            border_color_focus: mod.tokens.accent
            border_color_empty: mod.tokens.border
            border_radius: theme.radius_s
        }
        draw_text +: {
            color: mod.tokens.text_bright
            color_hover: mod.tokens.text
            color_focus: mod.tokens.text
            color_empty: mod.tokens.text_subtle
            color_empty_hover: mod.tokens.text_muted
        }
        draw_cursor +: {color: mod.tokens.accent}
    }

    mod.widgets.ViewTab = InventoryButton{
        width: Fit height: 24
        padding: Inset{left: 8 right: 8 top: 0 bottom: 0}
        align: Align{x: 0.5 y: 0.5}
        draw_text +: {
            color: mod.tokens.text_secondary
            color_hover: theme.color_white
            color_down: theme.color_white
            text_style +: {font_size: theme.font_size_p}
        }
        draw_bg +: {
            color: mod.tokens.surface
            color_hover: mod.tokens.surface_raised
            color_down: mod.tokens.surface_hover
            border_radius: theme.radius_s
        }
    }

    // The Refresh control: a flat tab that leads with the refresh arrow.
    mod.widgets.RefreshTab = mod.widgets.ViewTab{
        icon_walk: Walk{width: 12.0 height: 12.0 margin: Inset{right: 5}}
        draw_icon +: {
            svg: crate_resource("self:resources/icons/refresh.svg")
            color: mod.tokens.text_secondary
        }
    }

    mod.widgets.DetailFields = View{
        width: Fill height: Fit
        flow: Down spacing: theme.space_2
        padding: Inset{top: theme.space_2}
        // The block takes the pointer so a long name can show its full text in a tip.
        detail_name_block := View{
            width: Fill height: Fit cursor: MouseCursor.Default
            detail_name := Label{width: Fill height: Fit max_lines: 2 text_overflow: Ellipsis text: "" draw_text.color: theme.color_white draw_text.text_style: theme.font_title_s}
        }
        View{
            width: Fill height: Fit flow: Right spacing: 8
            copy_resource_id := mod.widgets.InspectorAction{text: "Copy ID"}
            open_resource_graph := mod.widgets.InspectorAction{
                text: "Relationships"
                icon_walk: Walk{width: 12. height: 12.}
                draw_icon +: {svg: crate_resource("makepad_widgets:resources/icons/tab_tree.svg")}
            }
        }
        View{
            width: Fill height: Fit flow: Down spacing: 1
            mod.widgets.FieldKey{text: "ACCOUNT"}
            detail_account := mod.widgets.DetailLink{text: ""}
        }
        View{
            width: Fill height: Fit flow: Down spacing: 1
            mod.widgets.FieldKey{text: "REGION"}
            detail_region := mod.widgets.DetailLink{text: ""}
        }
        View{
            width: Fill height: Fit flow: Down spacing: 1
            mod.widgets.FieldKey{text: "KIND"}
            detail_kind := mod.widgets.DetailLink{text: ""}
        }
        View{
            width: Fill height: Fit flow: Down spacing: 1
            mod.widgets.FieldKey{text: "ID"}
            detail_id := mod.widgets.FieldValue{text: ""}
        }
        View{
            width: Fill height: Fit flow: Down spacing: 1
            mod.widgets.FieldKey{text: "RECORD"}
            detail_record := mod.widgets.FieldValue{text: ""}
        }
        View{
            width: Fill height: Fit flow: Down spacing: 1
            mod.widgets.FieldKey{text: "FIRST SEEN · UTC"}
            detail_first_seen := mod.widgets.FieldValue{text: ""}
        }
        View{
            width: Fill height: Fit flow: Down spacing: 1
            mod.widgets.FieldKey{text: "LAST CHANGED · UTC"}
            // Two lines, so the relative age after the instant is not ellipsized away.
            detail_last_changed := mod.widgets.FieldValue{text: "" max_lines: 2}
        }
        detail_hash_block := View{
            width: Fill height: Fit flow: Down spacing: 1 cursor: MouseCursor.Default
            mod.widgets.FieldKey{text: "CONTENT HASH"}
            detail_hash := mod.widgets.FieldValue{text: ""}
        }
    }
}
