use makepad_widgets::*;

script_mod! {
    use mod.prelude.widgets.*
    use mod.widgets.*

    // App palette: every colour the DSL uses, named by the role it plays. Values are the
    // former literals, so a value changes here and nowhere else. Read as mod.tokens.<name>.
    mod.tokens = {
        // named
        accent: #55d9cb
        clear: #00000000
        scrim: #0000008c
        selection: #42d6c4
        surface_app: #071522
        surface_rail: #0c1c29
        white: #ffffff
        // surface
        surface_01: #081824
        surface_02: #091923
        surface_03: #101b2a
        surface_04: #0b1d29
        surface_05: #0b1d2b
        surface_06: #0c1e2a
        surface_07: #0d202d
        surface_08: #0d202e
        surface_09: #0e202c
        surface_10: #0e2330
        surface_11: #0e2332
        surface_12: #102330
        surface_13: #0d2431
        surface_14: #102534
        surface_15: #182438
        surface_16: #102735
        surface_17: #12263a
        surface_18: #102b3b
        surface_19: #172b37
        surface_20: #122e3c
        surface_21: #122e3d
        surface_22: #12303d
        surface_23: #153342
        surface_24: #153343
        surface_25: #233044
        surface_26: #153742
        surface_27: #203746
        surface_28: #223653
        surface_29: #203946
        surface_30: #263849
        surface_31: #203a47
        surface_32: #1e3b54
        surface_33: #1a3e4b
        surface_34: #19404b
        surface_35: #194352
        surface_36: #1b4352
        surface_37: #244150
        surface_38: #214454
        surface_39: #1a4a52
        surface_40: #2b4653
        surface_41: #1d4a59
        surface_42: #1d4b55
        surface_43: #2a4669
        surface_44: #245d69
        surface_45: #235f66
        surface_46: #286271
        surface_47: #4b6f7d
        surface_48: #56717d
        surface_49: #849aa3
        surface_50: #8fa9b5
        surface_51: #aabdc2
        surface_52: #a9bdcd
        surface_53: #c1d0dc
        surface_54: #c2d5d9
        surface_55: #c5d6dc
        surface_56: #c6d6e0
        surface_57: #c9d8dc
        surface_58: #d2e0e3
        surface_59: #ddf8f2
        surface_60: #eaf5f5
        surface_61: #edf6f6
        surface_62: #eff6fc
        surface_63: #f3fbfa
        surface_64: #e8fffb
        // border
        border_01: #0b1d29
        border_02: #0e2332
        border_03: #1b3644
        border_04: #1d3947
        border_05: #1e3947
        border_06: #203b49
        border_07: #203c49
        border_08: #203d4c
        border_09: #2b3a52
        border_10: #25414d
        border_11: #234252
        border_12: #214454
        border_13: #274957
        border_14: #2b5566
        border_15: #2d5663
        border_16: #315968
        border_17: #32616a
        border_18: #3e777b
        border_19: #6f8f9c
        border_20: #50c9bb
        border_21: #9fc3cb
        border_22: #71dcdb
        // text
        text_01: #587784
        text_02: #718b96
        text_03: #78909a
        text_04: #78919a
        text_05: #78929f
        text_06: #79939d
        text_07: #849ca6
        text_08: #83a0aa
        text_09: #75a5b2
        text_10: #8ca4ad
        text_11: #8ba5af
        text_12: #8da5af
        text_13: #91a5ae
        text_14: #8fa6af
        text_15: #91a8b1
        text_16: #91a9ba
        text_17: #9db3c1
        text_18: #a0b5bc
        text_19: #a4b7cc
        text_20: #a6b8c8
        text_21: #52d5c6
        text_22: #abbcce
        text_23: #a9bdcd
        text_24: #67d7c9
        text_25: #b3c4ca
        text_26: #b1c6ce
        text_27: #b6c6cb
        text_28: #9acaff
        text_29: #b8c9d6
        text_30: #e6c48f
        text_31: #c1d1dc
        text_32: #c4d5da
        text_33: #a4e3dc
        text_34: #d3e3e6
        text_35: #d8e3e8
        text_36: #d8e4e7
        text_37: #d4e6e8
        text_38: #d9e5e8
        text_39: #e0ebf5
        text_40: #e2eded
        text_41: #e4eff0
        text_42: #e9f3f4
        text_43: #e1f6f2
        text_44: #dff8f3
        text_45: #eef4ff
        text_46: #edf6f5
        text_47: #eef5ff
        text_48: #eff6f5
        text_49: #ecf7f6
        text_50: #eff6fc
        text_51: #f0f7f7
        text_52: #f2f7f7
        // caret
        caret_01: #57d6c7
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
        draw_text.color: mod.tokens.text_20
        draw_text.text_style: theme.font_bold{font_size: theme.type_label_s_size}
    }

    mod.widgets.ColumnHead = Label{
        height: Fit
        draw_text.color: mod.tokens.text_23
        draw_text.text_style: theme.font_bold{font_size: theme.type_label_s_size}
    }

    // Sortable column headings: the column-head type on a flat button. The active
    // column carries its direction caret in the text (see table/sort.rs). A header
    // draws no box at all, not even the keyboard focus ring: focus shows as text.
    mod.widgets.ColumnSort = InventoryButton{
        height: Fit
        margin: 0
        padding: Inset{left: 0 right: 0 top: 0 bottom: 0}
        align: Align{x: 0.0 y: 0.5}
        label_align: Align{x: 0.0 y: 0.5}
        draw_bg +: {
            pixel: fn() {
                return vec4(0.0)
            }
        }
        draw_text +: {
            color: mod.tokens.surface_52
            color_hover: mod.tokens.surface_62
            color_down: mod.tokens.white
            color_focus: mod.tokens.surface_62
            text_style: theme.font_bold{font_size: theme.type_label_s_size}
        }
    }

    mod.widgets.FieldKey = Label{
        height: Fit
        draw_text.color: mod.tokens.text_20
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
            color: mod.tokens.surface_18
            color_hover: mod.tokens.surface_36
            color_down: mod.tokens.surface_44
            border_color: mod.tokens.border_12
            border_color_hover: mod.tokens.selection
            border_color_down: mod.tokens.accent
            border_radius: theme.radius_s
        }
        draw_text +: {
            color: mod.tokens.surface_55
            color_hover: mod.tokens.surface_63
            color_down: mod.tokens.white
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
            color: mod.tokens.surface_56
            color_hover: theme.color_white
            color_down: theme.color_white
            text_style +: {font_size: theme.font_size_p}
        }
        draw_bg +: {
            color: mod.tokens.surface_rail
            color_hover: mod.tokens.surface_21
            color_focus: mod.tokens.surface_13
            color_down: mod.tokens.surface_33
            color_empty: mod.tokens.surface_13
            border_color: mod.tokens.surface_rail
            border_color_hover: mod.tokens.border_15
            border_color_focus: mod.tokens.accent
            border_color_empty: mod.tokens.border_08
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
            color: mod.tokens.surface_13
            color_hover: mod.tokens.surface_21
            color_down: mod.tokens.surface_33
            color_active: mod.tokens.surface_39
            color_focus: mod.tokens.surface_13
            border_color: mod.tokens.border_19
            border_color_hover: mod.tokens.border_21
            border_color_down: mod.tokens.accent
            border_color_active: mod.tokens.accent
            border_color_focus: mod.tokens.accent
            mark_color_active: mod.tokens.surface_64
            mark_color_active_hover: mod.tokens.white
            mark_color_focus: mod.tokens.surface_64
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
            color: mod.tokens.surface_13
            color_hover: mod.tokens.surface_21
            color_focus: mod.tokens.surface_05
            color_empty: mod.tokens.surface_13
            border_color: mod.tokens.border_08
            border_color_hover: mod.tokens.border_15
            border_color_focus: mod.tokens.accent
            border_color_empty: mod.tokens.border_08
            border_radius: theme.radius_s
        }
        draw_text +: {
            color: mod.tokens.surface_58
            color_hover: mod.tokens.surface_61
            color_focus: mod.tokens.surface_61
            color_empty: mod.tokens.surface_49
            color_empty_hover: mod.tokens.surface_51
        }
        draw_cursor +: {color: mod.tokens.accent}
    }

    mod.widgets.ViewTab = InventoryButton{
        width: Fit height: 24
        padding: Inset{left: 8 right: 8 top: 0 bottom: 0}
        align: Align{x: 0.5 y: 0.5}
        draw_text +: {
            color: mod.tokens.surface_53
            color_hover: theme.color_white
            color_down: theme.color_white
            text_style +: {font_size: theme.font_size_p}
        }
        draw_bg +: {
            color: mod.tokens.surface_05
            color_hover: mod.tokens.surface_21
            color_down: mod.tokens.surface_33
            border_radius: theme.radius_s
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
