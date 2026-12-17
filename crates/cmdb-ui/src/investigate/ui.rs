use super::InvestigationPanel;
use makepad_widgets::*;

script_mod! {
    use mod.prelude.widgets.*
    use mod.widgets.*

    let InvestigationTreeRow = View{
        width: Fill height: 31
        flow: Down
        row_head := RoundedView{
            width: Fill height: 30 new_batch: true
            flow: Right spacing: 0
            align: Align{y: 0.5}
            padding: Inset{left: 0 right: 8 top: 0 bottom: 0}
            draw_bg.color: mod.tokens.transparent
            // A View reports finger/hover actions only when it has a cursor;
            // without one, row selection and hover never fired.
            cursor: MouseCursor.Hand
            // Connectors are shapes, not box-drawing glyphs: the bundled UI
            // fonts lack them, so text connectors painted as tofu.
            tree_indent := SolidView{
                width: 0 height: Fill
                draw_bg +: {
                    // Bit `c` of `rails` keeps a guide in column `c`; `last` ends
                    // the row's own connector at its branch.
                    rails: instance(0.0)
                    last: instance(1.0)
                    // Hard-edged 1px lines: an antialiased 1px SDF rect painted
                    // at a fraction of its colour and the guides vanished.
                    pixel: fn() {
                        let p = self.pos * self.rect_size
                        let column = floor(p.x / 18.0)
                        let own = floor(self.rect_size.x / 18.0 + 0.5) - 1.0
                        let x = column * 18.0 + 8.0
                        let mid = floor(self.rect_size.y * 0.5)
                        let on_guide = p.x >= x && p.x < x + 1.0
                        if column >= own {
                            let stem_end = mix(self.rect_size.y, mid + 1.0, self.last)
                            let on_stem = on_guide && p.y < stem_end
                            let on_branch = p.x >= x && p.y >= mid && p.y < mid + 1.0
                            if on_stem || on_branch {
                                return mod.tokens.surface_muted
                            }
                        } else {
                            let bit = fract(floor(self.rails / pow(2.0, column)) * 0.5)
                            if on_guide && bit > 0.25 {
                                return mod.tokens.surface_hover
                            }
                        }
                        return vec4(0.0, 0.0, 0.0, 0.0)
                    }
                }
            }
            expand := ButtonFlatter{
                width: 18 height: 28
                margin: 0
                padding: 0
                text: ""
                draw_bg +: {
                    open: instance(0.0)
                    leaf: instance(0.0)
                    pixel: fn() {
                        let sdf = Sdf2d.viewport(self.pos * self.rect_size)
                        let cx = self.rect_size.x * 0.5
                        let cy = self.rect_size.y * 0.5
                        if self.leaf > 0.5 {
                            sdf.circle(cx, cy, 1.75)
                            sdf.fill(mod.tokens.surface_muted)
                        } else {
                            let s = 3.5
                            if self.open > 0.5 {
                                sdf.move_to(cx - s, cy - s * 0.5)
                                sdf.line_to(cx, cy + s * 0.5)
                                sdf.line_to(cx + s, cy - s * 0.5)
                            } else {
                                sdf.move_to(cx - s * 0.5, cy - s)
                                sdf.line_to(cx + s * 0.5, cy)
                                sdf.line_to(cx - s * 0.5, cy + s)
                            }
                            sdf.stroke(mix(mod.tokens.text_subtle, mod.tokens.text, self.hover), 1.5)
                        }
                        return sdf.result
                    }
                }
            }
            node_label := Label{
                width: 242 height: Fit
                margin: Inset{left: 4}
                max_lines: 1 text_overflow: Ellipsis
                text: ""
                draw_text.color: mod.tokens.text_bright
                draw_text.text_style: theme.font_body_s
            }
            node_kind := Label{
                width: 76 height: Fit
                max_lines: 1 text_overflow: Ellipsis
                text: ""
                draw_text.color: mod.tokens.text_subtle
                draw_text.text_style: theme.font_code
            }
            node_preview := Label{
                width: Fill height: Fit
                max_lines: 1 text_overflow: Ellipsis
                text: ""
                draw_text.color: mod.tokens.text_subtle
                draw_text.text_style: theme.font_code
            }
        }
        SolidView{width: Fill height: 1 draw_bg.color: mod.tokens.surface_raised}
    }

    mod.widgets.InvestigationPanelBase = #(InvestigationPanel::register_widget(vm))
    mod.widgets.InvestigationPanel = set_type_default() do mod.widgets.InvestigationPanelBase{
        width: Fill height: Fill
        flow: Down spacing: 10
        padding: Inset{left: 16 right: 16 top: 12 bottom: 0}
        draw_bg.color: mod.tokens.bg
        // Resource header: one card with the title, the labelled fact chips and the
        // primary action. Chips wrap onto a second line rather than run off the card.
        RoundedView{
            width: Fill height: Fit
            flow: Down spacing: 12
            padding: Inset{left: 18 right: 18 top: 14 bottom: 14}
            draw_bg.color: mod.tokens.surface
            draw_bg.border_color: mod.tokens.surface_hover
            draw_bg.border_radius: theme.radius_s
            View{
                width: Fill height: Fit
                flow: Right spacing: 16
                align: Align{y: 0.0}
                View{
                    width: Fill height: Fit
                    flow: Down spacing: 5
                    Label{
                        height: Fit
                        text: "RESOURCE INVESTIGATION"
                        draw_text.color: mod.tokens.text_link
                        draw_text.text_style: theme.font_bold{font_size: theme.type_label_s_size}
                    }
                    record_title := Label{
                        width: Fill height: Fit max_lines: 1 text_overflow: Ellipsis
                        text: "Select a resource"
                        draw_text.color: mod.tokens.text
                        draw_text.text_style: theme.font_title_m
                    }
                    baseline_delta := Label{
                        width: Fill height: Fit max_lines: 2 text_overflow: Ellipsis
                        visible: false
                        text: ""
                        draw_text.color: mod.tokens.text_link
                        draw_text.text_style: theme.font_body_s
                    }
                }
                View{
                    width: Fit height: Fit
                    flow: Right spacing: 8
                    align: Align{y: 0.5}
                    // Shown only while there is a status message (see set_record_status).
                    record_status_pill := RoundedView{
                        width: Fit height: 22 visible: false
                        padding: Inset{left: 9 right: 9 top: 0 bottom: 0}
                        align: Align{y: 0.5}
                        draw_bg.color: mod.tokens.surface_raised
                        draw_bg.border_color: mod.tokens.success
                        draw_bg.border_radius: 11
                        record_action_status := Label{
                            width: Fit height: Fit max_lines: 1
                            text: ""
                            draw_text.color: mod.tokens.success
                            draw_text.text_style: theme.font_body_s
                        }
                    }
                    copy_record := ButtonFlatter{
                        width: Fit height: 30 text: "Copy record"
                        padding: Inset{left: 14 right: 14 top: 0 bottom: 0}
                        draw_bg +: {
                            color: mod.tokens.surface_selected
                            color_hover: mod.tokens.surface_hover
                            color_down: mod.tokens.surface_selected
                            border_color: mod.tokens.accent
                            border_color_hover: mod.tokens.accent
                            border_radius: theme.radius_s
                        }
                        draw_text +: {color: mod.tokens.text_strong color_hover: mod.tokens.text_strong}
                    }
                }
            }
            record_chips := View{
                width: Fill height: Fit
                flow: Down spacing: 8
                visible: false
                // Identity facts: kind, account, region and id.
                record_identity := View{
                width: Fill height: Fit
                flow: Flow.Right{wrap: true}
                spacing: 8
                RoundedView{
                    width: Fit height: 24
                    flow: Right spacing: 6
                    align: Align{y: 0.5}
                    padding: Inset{left: 8 right: 8 top: 0 bottom: 0}
                    draw_bg.color: mod.tokens.surface_raised
                    draw_bg.border_color: mod.tokens.border
                    draw_bg.border_radius: 12
                    Label{width: Fit height: Fit text: "KIND" draw_text.color: mod.tokens.text_subtle draw_text.text_style: theme.font_bold{font_size: theme.type_label_s_size}}
                    chip_kind_value := Label{width: Fit height: Fit max_lines: 1 text: "" draw_text.color: mod.tokens.text_bright draw_text.text_style: theme.font_body_s}
                }
                RoundedView{
                    width: Fit height: 24
                    flow: Right spacing: 6
                    align: Align{y: 0.5}
                    padding: Inset{left: 8 right: 8 top: 0 bottom: 0}
                    draw_bg.color: mod.tokens.surface_raised
                    draw_bg.border_color: mod.tokens.border
                    draw_bg.border_radius: 12
                    Label{width: Fit height: Fit text: "ACCOUNT" draw_text.color: mod.tokens.text_subtle draw_text.text_style: theme.font_bold{font_size: theme.type_label_s_size}}
                    chip_account_value := Label{width: Fit height: Fit max_lines: 1 text: "" draw_text.color: mod.tokens.text_bright draw_text.text_style: theme.font_body_s}
                }
                RoundedView{
                    width: Fit height: 24
                    flow: Right spacing: 6
                    align: Align{y: 0.5}
                    padding: Inset{left: 8 right: 8 top: 0 bottom: 0}
                    draw_bg.color: mod.tokens.surface_raised
                    draw_bg.border_color: mod.tokens.border
                    draw_bg.border_radius: 12
                    Label{width: Fit height: Fit text: "REGION" draw_text.color: mod.tokens.text_subtle draw_text.text_style: theme.font_bold{font_size: theme.type_label_s_size}}
                    chip_region_value := Label{width: Fit height: Fit max_lines: 1 text: "" draw_text.color: mod.tokens.text_bright draw_text.text_style: theme.font_body_s}
                }
                RoundedView{
                    width: Fit height: 24
                    flow: Right spacing: 6
                    align: Align{y: 0.5}
                    padding: Inset{left: 8 right: 8 top: 0 bottom: 0}
                    draw_bg.color: mod.tokens.surface_raised
                    draw_bg.border_color: mod.tokens.border
                    draw_bg.border_radius: 12
                    Label{width: Fit height: Fit text: "ID" draw_text.color: mod.tokens.text_subtle draw_text.text_style: theme.font_bold{font_size: theme.type_label_s_size}}
                    chip_id_value := Label{width: Fit height: Fit max_lines: 1 text: "" draw_text.color: mod.tokens.text_bright draw_text.text_style: theme.font_code}
                }
            }
            // Lifecycle facts: first seen, last change and size.
            record_lifecycle := View{
                width: Fill height: Fit
                flow: Flow.Right{wrap: true}
                spacing: 8
                RoundedView{
                    width: Fit height: 24
                    flow: Right spacing: 6
                    align: Align{y: 0.5}
                    padding: Inset{left: 8 right: 8 top: 0 bottom: 0}
                    draw_bg.color: mod.tokens.surface_raised
                    draw_bg.border_color: mod.tokens.border
                    draw_bg.border_radius: 12
                    Label{width: Fit height: Fit text: "FIRST SEEN" draw_text.color: mod.tokens.text_subtle draw_text.text_style: theme.font_bold{font_size: theme.type_label_s_size}}
                    chip_first_value := Label{width: Fit height: Fit max_lines: 1 text: "" draw_text.color: mod.tokens.text_bright draw_text.text_style: theme.font_code}
                }
                RoundedView{
                    width: Fit height: 24
                    flow: Right spacing: 6
                    align: Align{y: 0.5}
                    padding: Inset{left: 8 right: 8 top: 0 bottom: 0}
                    draw_bg.color: mod.tokens.surface_raised
                    draw_bg.border_color: mod.tokens.border
                    draw_bg.border_radius: 12
                    Label{width: Fit height: Fit text: "LAST CHANGE" draw_text.color: mod.tokens.text_subtle draw_text.text_style: theme.font_bold{font_size: theme.type_label_s_size}}
                    chip_last_value := Label{width: Fit height: Fit max_lines: 1 text: "" draw_text.color: mod.tokens.text_bright draw_text.text_style: theme.font_code}
                }
                RoundedView{
                    width: Fit height: 24
                    flow: Right spacing: 6
                    align: Align{y: 0.5}
                    padding: Inset{left: 8 right: 8 top: 0 bottom: 0}
                    draw_bg.color: mod.tokens.surface_raised
                    draw_bg.border_color: mod.tokens.border
                    draw_bg.border_radius: 12
                    Label{width: Fit height: Fit text: "SIZE" draw_text.color: mod.tokens.text_subtle draw_text.text_style: theme.font_bold{font_size: theme.type_label_s_size}}
                    chip_size_value := Label{width: Fit height: Fit max_lines: 1 text: "" draw_text.color: mod.tokens.text_bright draw_text.text_style: theme.font_body_s}
                }
            }
            }
            // Limits on the record (value too large, field names unavailable) or the
            // load error when there is no record; empty otherwise.
            record_facts := Label{
                width: Fill height: Fit max_lines: 2 text_overflow: Ellipsis
                text: ""
                draw_text.color: mod.tokens.warning
                draw_text.text_style: theme.font_body_s
            }
        }
        // Comparison: a slim card with pin, the hint, and the difference counts.
        RoundedView{
            width: Fill height: Fit
            flow: Down spacing: 8
            padding: Inset{left: 18 right: 18 top: 10 bottom: 10}
            draw_bg.color: mod.tokens.surface
            draw_bg.border_color: mod.tokens.surface_hover
            draw_bg.border_radius: theme.radius_s
            View{width: Fill height: Fit flow: Right spacing: 10 align: Align{y: 0.5}
                pin_comparison := ButtonFlatter{width: Fit height: 27 text: "Pin current" padding: Inset{left: 10 right: 10 top: 0 bottom: 0} draw_text +: {color: mod.tokens.text_link color_hover: mod.tokens.text_strong}}
                clear_comparison := ButtonFlatter{visible: false width: Fit height: 27 text: "Clear pin" padding: Inset{left: 10 right: 10 top: 0 bottom: 0} draw_text +: {color: mod.tokens.text_subtle color_hover: mod.tokens.text}}
                trace_comparison := ButtonFlatter{visible: false width: Fit height: 27 text: "Find path A → B" enabled: false padding: Inset{left: 9 right: 9 top: 0 bottom: 0} draw_text +: {color: mod.tokens.text_link color_hover: mod.tokens.text_strong color_disabled: theme.color_text_meta}}
                View{width: Fill height: 1}
                diff_previous := ButtonFlatter{visible: false width: Fit height: 27 text: "‹" draw_text +: {color: mod.tokens.text_subtle color_hover: mod.tokens.text_strong}}
                diff_next := ButtonFlatter{visible: false width: Fit height: 27 text: "›" draw_text +: {color: mod.tokens.text_subtle color_hover: mod.tokens.text_strong}}
            }
            comparison_identity := Label{visible: false width: Fill height: Fit max_lines: 2 text_overflow: Ellipsis text: "" draw_text.color: mod.tokens.text_subtle draw_text.text_style: theme.font_body_s}
            View{width: Fill height: Fit flow: Right spacing: 10 align: Align{y: 0.5}
                comparison_summary := Label{width: Fill height: Fit max_lines: 1 text_overflow: Ellipsis text: "Pin a resource to compare" draw_text.color: mod.tokens.text_faint draw_text.text_style: theme.font_body_s}
                comparison_counts := View{width: Fit height: Fit flow: Right spacing: 6 visible: false
                    RoundedView{
                        width: Fit height: 22
                        padding: Inset{left: 9 right: 9 top: 0 bottom: 0}
                        align: Align{y: 0.5}
                        draw_bg.color: mod.tokens.surface_raised
                        draw_bg.border_color: mod.tokens.success
                        draw_bg.border_radius: 11
                        pill_added := Label{width: Fit height: Fit max_lines: 1 text: "" draw_text.color: mod.tokens.success draw_text.text_style: theme.font_body_s}
                    }
                    RoundedView{
                        width: Fit height: 22
                        padding: Inset{left: 9 right: 9 top: 0 bottom: 0}
                        align: Align{y: 0.5}
                        draw_bg.color: mod.tokens.surface_raised
                        draw_bg.border_color: mod.tokens.danger
                        draw_bg.border_radius: 11
                        pill_removed := Label{width: Fit height: Fit max_lines: 1 text: "" draw_text.color: mod.tokens.danger draw_text.text_style: theme.font_body_s}
                    }
                    RoundedView{
                        width: Fit height: 22
                        padding: Inset{left: 9 right: 9 top: 0 bottom: 0}
                        align: Align{y: 0.5}
                        draw_bg.color: mod.tokens.surface_raised
                        draw_bg.border_color: mod.tokens.warning
                        draw_bg.border_radius: 11
                        pill_changed := Label{width: Fit height: Fit max_lines: 1 text: "" draw_text.color: mod.tokens.warning draw_text.text_style: theme.font_body_s}
                    }
                }
            }
            diff_position := Label{visible: false width: Fill height: Fit max_lines: 2 text_overflow: Ellipsis text: "" draw_text.color: mod.tokens.text_link draw_text.text_style: theme.font_code}
            comparison_values := View{visible: false width: Fill height: Fit flow: Right spacing: 12
                comparison_before := Label{width: Fill height: Fit max_lines: 2 text_overflow: Ellipsis text: "" draw_text.color: mod.tokens.text_secondary draw_text.text_style: theme.font_code}
                comparison_after := Label{width: Fill height: Fit max_lines: 2 text_overflow: Ellipsis text: "" draw_text.color: mod.tokens.text_secondary draw_text.text_style: theme.font_code}
            }
        }
        View{
            width: Fill height: 44
            flow: Right spacing: 12
            align: Align{y: 0.5}
            mod.widgets.IconSearch{}
            record_search := TextInput{
                width: 300 height: 30
                empty_text: "Search field names, paths, values…"
                padding: Inset{left: 10 right: 10 top: 5 bottom: 0}
                draw_bg +: {
                    color: mod.tokens.surface color_hover: mod.tokens.surface_raised color_focus: mod.tokens.surface
                    border_color: mod.tokens.border border_color_hover: mod.tokens.border_strong
                    border_color_focus: mod.tokens.selection border_radius: theme.radius_s
                }
                draw_text +: {color: mod.tokens.text_bright color_empty: mod.tokens.text_faint}
                draw_cursor +: {color: mod.tokens.accent}
            }
            search_status := Label{
                width: Fill height: Fit max_lines: 1 text_overflow: Ellipsis
                text: "Expand a map or array to browse its children"
                draw_text.color: mod.tokens.text_faint
                draw_text.text_style: theme.font_body_s
            }
            clear_search := ButtonFlatter{
                width: Fit height: 26 text: "Clear"
                draw_text +: {color: mod.tokens.text_subtle color_hover: mod.tokens.text}
            }
        }
        // Tree and detail: two cards that fill the rest of the height.
        View{
            width: Fill height: Fill
            flow: Right spacing: 12
            padding: Inset{left: 0 right: 0 top: 0 bottom: 16}
            RoundedView{
                width: Fill height: Fill
                flow: Down spacing: 0
                draw_bg.color: mod.tokens.surface
                draw_bg.border_color: mod.tokens.surface_hover
                draw_bg.border_radius: theme.radius_s
                View{
                    width: Fill height: 36
                    flow: Right spacing: 8
                    padding: Inset{left: 14 right: 14 top: 0 bottom: 0}
                    align: Align{y: 0.5}
                    Label{text: "STRUCTURE" draw_text.color: mod.tokens.text_subtle draw_text.text_style: theme.font_bold{font_size: theme.type_label_s_size}}
                    tree_count := Label{width: Fill height: Fit text: "" draw_text.color: mod.tokens.text_faint draw_text.text_style: theme.font_body_s}
                }
                SolidView{width: Fill height: 1 draw_bg.color: mod.tokens.surface_hover}
                tree_list := PortalList{
                    width: Fill height: Fill
                    padding: Inset{left: 8 right: 8 top: 6 bottom: 8}
                    scroll_bar: ScrollBar{}
                    spacing: 0
                    Row := CachedView{InvestigationTreeRow{}}
                    Empty := CachedView{View{
                        width: Fill height: 64
                        align: Align{x: 0.0 y: 0.5}
                        padding: Inset{left: 6}
                        empty_tree := Label{
                            width: Fill height: Fit
                            text: "Choose a resource to inspect its record."
                            draw_text.color: mod.tokens.text_subtle
                            draw_text.text_style: theme.font_body_s
                        }
                    }}
                }
            }
            RoundedView{
                width: 440 height: Fill
                flow: Down spacing: 0
                draw_bg.color: mod.tokens.surface
                draw_bg.border_color: mod.tokens.surface_hover
                draw_bg.border_radius: theme.radius_s
                View{
                    width: Fill height: 36
                    flow: Right spacing: 8
                    padding: Inset{left: 14 right: 12 top: 0 bottom: 0}
                    align: Align{y: 0.5}
                    Label{text: "FIELD DETAIL" draw_text.color: mod.tokens.text_subtle draw_text.text_style: theme.font_bold{font_size: theme.type_label_s_size}}
                    copy_value := ButtonFlatter{
                        width: Fit height: 25 text: "Copy value"
                        padding: Inset{left: 8 right: 8 top: 0 bottom: 0}
                        icon_walk: Walk{width: 12 height: 12 margin: Inset{right: 5}}
                        draw_icon +: {
                            svg: crate_resource("self:resources/icons/copy.svg")
                            color: mod.tokens.text_link
                        }
                        draw_text +: {color: mod.tokens.text_link color_hover: mod.tokens.text_strong}
                    }
                }
                SolidView{width: Fill height: 1 draw_bg.color: mod.tokens.surface_hover}
                ScrollYView{
                    width: Fill height: Fill
                    flow: Down spacing: 12
                    padding: Inset{left: 14 right: 14 top: 14 bottom: 14}
                    selected_path := Label{
                        width: Fill height: Fit
                        text: "$"
                        draw_text.color: mod.tokens.accent
                        draw_text.text_style: theme.font_code
                    }
                    selected_type := Label{
                        width: Fill height: Fit
                        text: "Waiting for resource"
                        draw_text.color: mod.tokens.text_faint
                        draw_text.text_style: theme.font_body_s
                    }
                    RoundedView{
                        width: Fill height: Fit
                        padding: Inset{left: 12 right: 12 top: 10 bottom: 10}
                        draw_bg.color: mod.tokens.bg
                        draw_bg.border_color: mod.tokens.surface_hover
                        draw_bg.border_radius: theme.radius_s
                        selected_value := Label{
                            width: Fill height: Fit
                            text: ""
                            draw_text.color: mod.tokens.text_bright
                            draw_text.text_style: theme.font_code
                        }
                    }
                }
            }
        }
    }
}
