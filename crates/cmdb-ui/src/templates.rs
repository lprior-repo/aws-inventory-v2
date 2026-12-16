use makepad_widgets::*;

script_mod! {
    use mod.prelude.widgets.*
    use mod.widgets.*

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
        draw_text.color: #a6b8c8
        draw_text.text_style: theme.font_bold{font_size: theme.type_label_s_size}
    }

    mod.widgets.ColumnHead = Label{
        height: Fit
        draw_text.color: #a9bdcd
        draw_text.text_style: theme.font_bold{font_size: theme.type_label_s_size}
    }

    // Sortable column headings: the column-head type on a flat button. The active
    // column carries its direction caret in the text (see table/sort.rs).
    mod.widgets.ColumnSort = InventoryButton{
        height: Fit
        margin: 0
        padding: Inset{left: 0 right: 0 top: 0 bottom: 0}
        align: Align{x: 0.0 y: 0.5}
        label_align: Align{x: 0.0 y: 0.5}
        draw_bg +: {
            color: #00000000
            color_hover: #00000000
            color_down: #00000000
            color_focus: #00000000
            border_color: #00000000
            border_color_hover: #00000000
            border_color_down: #00000000
            border_size: 0.0
            border_radius: 0.0
        }
        draw_text +: {
            color: #a9bdcd
            color_hover: #eff6fc
            color_down: #ffffff
            text_style: theme.font_bold{font_size: theme.type_label_s_size}
        }
    }

    mod.widgets.FieldKey = Label{
        height: Fit
        draw_text.color: #a6b8c8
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
            color: #55d9cb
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
            color: #102b3b
            color_hover: #1b4352
            color_down: #245d69
            border_color: #214454
            border_color_hover: #42d6c4
            border_color_down: #55d9cb
            border_radius: theme.radius_s
        }
        draw_text +: {
            color: #c5d6dc
            color_hover: #f3fbfa
            color_down: #ffffff
            text_style +: {font_size: theme.font_size_p}
        }
    }

    mod.widgets.RailMark = SolidView{
        width: 3 height: 18
        visible: false
        draw_bg.color: #42d6c4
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
            color: #c6d6e0
            color_hover: theme.color_white
            color_down: theme.color_white
            text_style +: {font_size: theme.font_size_p}
        }
        draw_bg +: {
            color: #0c1c29
            color_hover: #122e3d
            color_focus: #0d2431
            color_down: #1a3e4b
            color_empty: #0d2431
            border_color: #0c1c29
            border_color_hover: #2d5663
            border_color_focus: #55d9cb
            border_color_empty: #203d4c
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
            color: #0d2431
            color_hover: #122e3d
            color_down: #1a3e4b
            color_active: #1a4a52
            color_focus: #0d2431
            border_color: #6f8f9c
            border_color_hover: #9fc3cb
            border_color_down: #55d9cb
            border_color_active: #55d9cb
            border_color_focus: #55d9cb
            mark_color_active: #e8fffb
            mark_color_active_hover: #ffffff
            mark_color_focus: #e8fffb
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
            color: #0d2431
            color_hover: #122e3d
            color_focus: #0b1d2b
            color_empty: #0d2431
            border_color: #203d4c
            border_color_hover: #2d5663
            border_color_focus: #55d9cb
            border_color_empty: #203d4c
            border_radius: theme.radius_s
        }
        draw_text +: {
            color: #d2e0e3
            color_hover: #edf6f6
            color_focus: #edf6f6
            color_empty: #849aa3
            color_empty_hover: #aabdc2
        }
        draw_cursor +: {color: #55d9cb}
    }

    mod.widgets.ViewTab = InventoryButton{
        width: Fit height: 24
        padding: Inset{left: 8 right: 8 top: 0 bottom: 0}
        align: Align{x: 0.5 y: 0.5}
        draw_text +: {
            color: #c1d0dc
            color_hover: theme.color_white
            color_down: theme.color_white
            text_style +: {font_size: theme.font_size_p}
        }
        draw_bg +: {
            color: #0b1d2b
            color_hover: #122e3d
            color_down: #1a3e4b
            border_radius: theme.radius_s
        }
    }

    mod.widgets.DetailFields = View{
        width: Fill height: Fit
        flow: Down spacing: theme.space_2
        padding: Inset{top: theme.space_2}
        detail_name := Label{width: Fill height: Fit max_lines: 2 text_overflow: Ellipsis text: "" draw_text.color: theme.color_white draw_text.text_style: theme.font_title_s}
        View{
            width: Fill height: Fit flow: Right spacing: 8
            copy_resource_id := mod.widgets.InspectorAction{text: "Copy ID"}
            open_resource_graph := mod.widgets.InspectorAction{text: "Relationships"}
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
        View{
            width: Fill height: Fit flow: Down spacing: 1
            mod.widgets.FieldKey{text: "CONTENT HASH"}
            detail_hash := mod.widgets.FieldValue{text: ""}
        }
    }
}
