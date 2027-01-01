use super::OperationsPanel;
use super::ring::{DrawOutcomeRing, OutcomeRing};
use makepad_widgets::{ScriptApply, ScriptMod, ScriptNew, ScriptValue, ScriptVm, WidgetRegister};

makepad_widgets::script_mod! {
    use mod.prelude.widgets.*
    use mod.widgets.*

    mod.widgets.OperationsMetric = ButtonFlatter{
        width: Fill height: Fill
        align: Align{x: 0.0 y: 0.5}
        padding: Inset{left: 14 right: 8 top: 0 bottom: 0}
        text: ""
        draw_bg +: {
            color: mod.tokens.surface_raised
            color_hover: mod.tokens.surface_raised
            color_down: mod.tokens.surface_hover
            color_focus: mod.tokens.surface_raised
            border_color: mod.tokens.border
            border_color_hover: mod.tokens.border_strong
            border_color_down: mod.tokens.accent
            border_color_focus: mod.tokens.border
            border_radius: theme.radius_s
        }
        draw_text +: {
            color: mod.tokens.text_secondary
            color_hover: mod.tokens.text_strong
            color_down: mod.tokens.text_strong
            color_focus: mod.tokens.text_secondary
            text_style: theme.font_body_s
        }
    }

    mod.widgets.OperationsToggle = mod.widgets.OperationsMetric{
        width: Fit height: 32
        align: Align{x: 0.5 y: 0.5}
        padding: Inset{left: 12 right: 12 top: 0 bottom: 0}
    }

    let OperationsTile = View{width: Fill height: 56 flow: Overlay}
    let OperationsTileFace = View{
        width: Fill height: Fill
        flow: Down spacing: 3
        align: Align{y: 0.5}
        padding: Inset{left: 16 right: 8 top: 0 bottom: 0}
    }
    let OperationsTileCount = Label{
        padding: Inset{left: 0 right: 0 top: 0 bottom: 0}
        width: Fill height: Fit text: "0"
        draw_text.color: mod.tokens.text
        draw_text.text_style: theme.font_title_s
    }
    let OperationsTileCaption = Label{
        padding: Inset{left: 0 right: 0 top: 0 bottom: 0}
        width: Fill height: Fit
        draw_text.color: mod.tokens.text_muted
        draw_text.text_style: theme.font_body_s
    }

    let OperationsScopeRow = View{
        width: Fill height: 72
        flow: Down spacing: 0
        scope_card := RoundedView{
            cursor: MouseCursor.Default
            width: Fill height: 71
            flow: Right spacing: 12
            align: Align{y: 0.5}
            padding: Inset{left: 13 right: 12 top: 7 bottom: 7}
            draw_bg.color: mod.tokens.surface
            draw_bg.border_color: mod.tokens.surface_hover
            draw_bg.border_radius: theme.radius_s
            View{
                width: Fill height: Fit
                flow: Down spacing: 5
                scope_title := Label{
                    width: Fill height: Fit max_lines: 1 text_overflow: Ellipsis
                    text: ""
                    draw_text.color: mod.tokens.text
                    draw_text.text_style: theme.font_body_s
                }
                View{
                    width: Fill height: Fit
                    flow: Right spacing: 8
                    issue_label := Label{
                        width: Fit height: Fit max_lines: 1
                        text: ""
                        draw_text.color: mod.tokens.warning
                        draw_text.text_style: theme.font_body_s
                    }
                    scope_meta := Label{
                        width: Fill height: Fit max_lines: 1 text_overflow: Ellipsis
                        text: ""
                        draw_text.color: mod.tokens.text_muted
                        draw_text.text_style: theme.font_body_s
                    }
                }
            }
            View{
                width: 108 height: Fit
                flow: Down spacing: 4
                outcome_pill := RoundedView{
                    width: Fit height: 20
                    padding: Inset{left: 8 right: 8 top: 0 bottom: 0}
                    align: Align{y: 0.5}
                    draw_bg.color: mod.tokens.surface_raised
                    draw_bg.border_color: mod.tokens.border
                    draw_bg.border_radius: 10
                    outcome_label := Label{
                        width: Fit height: Fit max_lines: 1
                        text: ""
                        draw_text.color: mod.tokens.warning
                        draw_text.text_style: theme.font_body_s
                    }
                }
                age_label := Label{
                    width: Fill height: Fit max_lines: 1
                    text: ""
                    draw_text.color: mod.tokens.text_muted
                    draw_text.text_style: theme.font_body_s
                }
            }
            open_scope := ButtonFlatter{
                width: 94 height: 28
                text: "Open region"
                align: Align{x: 0.5 y: 0.5}
                padding: Inset{left: 8 right: 8 top: 0 bottom: 0}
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
                    text_style: theme.font_body_s
                }
            }
        }
    }

    let OperationsEmpty = View{
        width: Fill height: 112
        align: Center
        empty_message := Label{
            width: Fill height: Fit
            text: "Loading API checks…"
            align: Align{x: 0.5 y: 0.5}
            draw_text.color: mod.tokens.text_subtle
            draw_text.text_style: theme.font_body_s
        }
    }

    mod.draw.DrawOutcomeRing = mod.std.set_type_default() do #(DrawOutcomeRing::script_shader(vm)){
        ..mod.draw.DrawQuad
        pixel: fn(){
            let v = self.pos * self.rect_size - self.rect_size * 0.5
            let radius = length(v)
            let turn = fract(atan2(v.x, -v.y) / 6.2831853)
            let band = clamp(4.5 - abs(radius - 30.5) + 0.5, 0.0, 1.0)
            let e1 = self.fractions.x
            let e2 = e1 + self.fractions.y
            let e3 = e2 + self.fractions.z
            let e4 = e3 + self.fractions.w
            let e5 = e4 + self.tail.x
            let e6 = e5 + self.tail.y
            let lit1 = clamp(turn * 4096.0, 0.0, 1.0) * clamp((e1 - turn) * 4096.0, 0.0, 1.0)
            let lit2 = clamp((turn - e1) * 4096.0, 0.0, 1.0) * clamp((e2 - turn) * 4096.0, 0.0, 1.0)
            let lit3 = clamp((turn - e2) * 4096.0, 0.0, 1.0) * clamp((e3 - turn) * 4096.0, 0.0, 1.0)
            let lit4 = clamp((turn - e3) * 4096.0, 0.0, 1.0) * clamp((e4 - turn) * 4096.0, 0.0, 1.0)
            let lit5 = clamp((turn - e4) * 4096.0, 0.0, 1.0) * clamp((e5 - turn) * 4096.0, 0.0, 1.0)
            let lit6 = clamp((turn - e5) * 4096.0, 0.0, 1.0) * clamp((e6 - turn) * 4096.0, 0.0, 1.0)
            let lit = lit1 + lit2 + lit3 + lit4 + lit5 + lit6
            let colour = vec3(0.333, 0.851, 0.796) * lit1 + vec3(0.941, 0.706, 0.161) * lit2 + vec3(0.780, 0.573, 0.918) * lit3 + vec3(0.490, 0.525, 0.588) * lit4 + vec3(1.0, 0.478, 0.565) * lit5 + vec3(0.306, 0.631, 1.0) * lit6
            let gap1 = min(min(turn, 1.0 - turn), abs(turn - e1))
            let gap2 = min(abs(turn - e2), abs(turn - e3))
            let gap3 = min(abs(turn - e4), min(abs(turn - e5), abs(turn - e6)))
            let apart = min(gap1, min(gap2, gap3))
            let seam = clamp((apart - 1.0 / 360.0) * 6.2831853 * radius + 0.5, 0.0, 1.0)
            let drawn = max(clamp((self.sweep - turn) * 6.2831853 * radius + 0.5, 0.0, 1.0), clamp((self.sweep - 0.9999) * 10000.0, 0.0, 1.0))
            let cover = seam * drawn * band
            let segment_alpha = lit * cover
            let track_alpha = band * 0.9 * (1.0 - segment_alpha)
            let track = vec3(0.106, 0.212, 0.267) * track_alpha
            return vec4(colour * cover + track, segment_alpha + track_alpha)
        }
    }

    mod.widgets.OutcomeRingBase = #(OutcomeRing::register_widget(vm))
    mod.widgets.OutcomeRing = set_type_default() do mod.widgets.OutcomeRingBase{
        width: Fill height: Fill
        draw_ring: mod.draw.DrawOutcomeRing{}
    }

    let TechnicalResults = View{
        width: Fill height: Fill
        flow: Down spacing: 12
        View{
            width: Fill height: Fit
            flow: Right spacing: 9
            align: Align{y: 0.5}
            View{
                width: 72 height: 72
                flow: Overlay
                align: Align{x: 0.5 y: 0.5}
                new_batch: true
                outcome_ring := mod.widgets.OutcomeRing{}
                ring_total := Label{
                    width: Fit height: Fit
                    text: "—"
                    draw_text.color: mod.tokens.text
                    draw_text.text_style: theme.font_title_s
                }
            }
            OperationsTile{
                outcome_complete := mod.widgets.OperationsMetric{a11y_name: "Complete"}
                OperationsTileFace{outcome_complete_count := OperationsTileCount{} OperationsTileCaption{text: "Complete"}}
            }
            OperationsTile{
                outcome_partial := mod.widgets.OperationsMetric{a11y_name: "Partial"}
                OperationsTileFace{outcome_partial_count := OperationsTileCount{} OperationsTileCaption{text: "Partial"}}
            }
            OperationsTile{
                outcome_inaccessible := mod.widgets.OperationsMetric{a11y_name: "Inaccessible"}
                OperationsTileFace{outcome_inaccessible_count := OperationsTileCount{} OperationsTileCaption{text: "Inaccessible"}}
            }
            OperationsTile{
                outcome_unsupported := mod.widgets.OperationsMetric{a11y_name: "Unsupported"}
                OperationsTileFace{outcome_unsupported_count := OperationsTileCount{} OperationsTileCaption{text: "Unsupported"}}
            }
            OperationsTile{
                outcome_failed := mod.widgets.OperationsMetric{a11y_name: "Failed"}
                OperationsTileFace{outcome_failed_count := OperationsTileCount{} OperationsTileCaption{text: "Failed"}}
            }
            OperationsTile{
                outcome_unobserved := mod.widgets.OperationsMetric{a11y_name: "Unobserved"}
                OperationsTileFace{outcome_unobserved_count := OperationsTileCount{} OperationsTileCaption{text: "Unobserved"}}
            }
        }
        View{
            width: Fill height: Fill
            flow: Right spacing: 15
            RoundedView{
                width: Fill height: Fill
                flow: Down spacing: 12
                padding: Inset{left: 15 right: 15 top: 14 bottom: 12}
                draw_bg.color: mod.tokens.border_subtle
                draw_bg.border_color: mod.tokens.surface_raised
                draw_bg.border_radius: theme.radius_s
                View{
                    width: Fill height: Fit
                    flow: Down spacing: 3
                    View{
                        width: Fill height: Fit
                        flow: Right spacing: 8
                        align: Align{y: 0.5}
                        Label{
                            width: Fill height: Fit
                            text: "API checks"
                            draw_text.color: mod.tokens.text
                            draw_text.text_style: theme.font_title_s
                        }
                        RoundedView{
                            width: Fit height: Fit
                            flow: Right spacing: 3
                            padding: Inset{left: 3 right: 3 top: 3 bottom: 3}
                            draw_bg.color: mod.tokens.surface
                            draw_bg.border_color: mod.tokens.border
                            draw_bg.border_radius: theme.radius_s
                            ops_outcome_excluded := mod.widgets.OperationsToggle{text: "No endpoint"}
                            ops_outcome_dns := mod.widgets.OperationsToggle{text: "DNS failures"}
                        }
                    }
                    ops_status := Label{
                        width: Fill height: Fit
                        text: "Loading API checks…"
                        draw_text.color: mod.tokens.text_subtle
                        draw_text.text_style: theme.font_body_s
                    }
                }
                View{
                    width: Fill height: Fit
                    flow: Right spacing: 8
                    align: Align{y: 0.5}
                    ops_search := mod.widgets.FilterInput{
                        width: Fill height: 34
                        empty_text: "Search checks"
                    }
                    RoundedView{
                        width: Fit height: Fit
                        flow: Right spacing: 3
                        padding: Inset{left: 3 right: 3 top: 3 bottom: 3}
                        draw_bg.color: mod.tokens.surface
                        draw_bg.border_color: mod.tokens.border
                        draw_bg.border_radius: theme.radius_s
                        ops_outcome_all := mod.widgets.OperationsToggle{text: "All checks"}
                        ops_outcome_failures := mod.widgets.OperationsToggle{text: "Failed or partial"}
                        ops_stale := mod.widgets.OperationsToggle{text: "Older than 7 days"}
                    }
                }
                View{
                    width: Fill height: 23
                    flow: Right spacing: 12
                    padding: Inset{left: 13 right: 12}
                    Label{width: Fill height: Fit text: "API CHECK / SWEEP" draw_text.color: mod.tokens.text_faint draw_text.text_style: theme.font_bold{font_size: theme.type_label_s_size}}
                    Label{width: 108 height: Fit text: "OUTCOME / AGE" draw_text.color: mod.tokens.text_faint draw_text.text_style: theme.font_bold{font_size: theme.type_label_s_size}}
                    Label{width: 94 height: Fit text: ""}
                }
                queue := PortalList{
                    width: Fill height: Fill
                    spacing: 6
                    scroll_bar: ScrollBar{}
                    ScopeRow := CachedView{OperationsScopeRow{}}
                    Empty := CachedView{OperationsEmpty{}}
                }
            }
            RoundedView{
                width: 290 height: Fill
                flow: Down spacing: 6
                padding: Inset{left: 16 right: 16 top: 12 bottom: 8}
                draw_bg.color: mod.tokens.surface
                draw_bg.border_color: mod.tokens.surface_hover
                draw_bg.border_radius: theme.radius_s
                ops_footprint_title := Label{
                    width: Fill height: Fit text: "STORED RECORDS"
                    draw_text.color: mod.tokens.text_subtle
                    draw_text.text_style: theme.font_bold{font_size: theme.type_label_s_size}
                }
                View{width: Fill height: Fit flow: Right
                    ops_resources_label := Label{width: Fill height: Fit text: "All records" draw_text.color: mod.tokens.text_muted draw_text.text_style: theme.font_body_s}
                    ops_resources := Label{width: Fit height: Fit text: "—" draw_text.color: mod.tokens.text draw_text.text_style: theme.font_bold}
                }
                ops_accounts_regions_row := View{width: Fill height: Fit flow: Right
                    Label{width: Fill height: Fit text: "Accounts / regions" draw_text.color: mod.tokens.text_muted draw_text.text_style: theme.font_body_s}
                    ops_accounts_regions := Label{width: Fit height: Fit text: "— / —" draw_text.color: mod.tokens.text draw_text.text_style: theme.font_bold}
                }
                SolidView{width: Fill height: 1 draw_bg.color: mod.tokens.surface_hover}
                ops_relation_title := Label{
                    width: Fill height: Fit text: "RELATIONSHIP MODEL"
                    draw_text.color: mod.tokens.text_subtle
                    draw_text.text_style: theme.font_bold{font_size: theme.type_label_s_size}
                }
                View{width: Fill height: Fit flow: Right
                    ops_edges_label := Label{width: Fill height: Fit text: "Relationships" draw_text.color: mod.tokens.text_muted draw_text.text_style: theme.font_body_s}
                    ops_edges := Label{width: Fit height: Fit text: "—" draw_text.color: mod.tokens.text draw_text.text_style: theme.font_bold}
                }
                View{width: Fill height: Fit flow: Right
                    ops_connected_label := Label{width: Fill height: Fit text: "Connected resources" draw_text.color: mod.tokens.text_muted draw_text.text_style: theme.font_body_s}
                    ops_connected := Label{width: Fit height: Fit text: "—" draw_text.color: mod.tokens.text draw_text.text_style: theme.font_bold}
                }
                View{width: Fill height: Fit flow: Right
                    ops_isolated_label := Label{width: Fill height: Fit text: "Isolated resources" draw_text.color: mod.tokens.text_muted draw_text.text_style: theme.font_body_s}
                    ops_isolated := Label{width: Fit height: Fit text: "—" draw_text.color: mod.tokens.text draw_text.text_style: theme.font_bold}
                }
            }
        }
    }

    let CheckCard = RoundedView{
        width: Fill height: Fit
        flow: Down spacing: 7
        padding: Inset{left: 18 right: 14 top: 16 bottom: 14}
        draw_bg.color: mod.tokens.surface
        draw_bg.border_color: mod.tokens.border
        draw_bg.border_radius: theme.radius_s
    }
    let CheckCaption = Label{
        width: Fill height: Fit padding: 0
        draw_text.color: mod.tokens.text
        draw_text.text_style: theme.font_bold{font_size: 13}
    }
    let CheckValue = Label{
        width: Fill height: Fit padding: 0
        text: "—"
        draw_text.text_style: theme.font_bold{font_size: 23}
    }
    let CheckNote = Label{
        width: Fill height: Fit
        draw_text.color: mod.tokens.text_secondary
        draw_text.text_style: theme.font_body_m
    }
    let CheckExplanation = CheckNote{
        padding: 0 height: 48
    }
    let StepRow = View{
        width: Fill height: Fit flow: Right spacing: 16
        padding: Inset{top: 10 bottom: 10}
        align: Align{y: 0.5}
    }
    let StepCount = Label{
        width: 92 height: Fit
        draw_text.color: mod.tokens.warning
        draw_text.text_style: theme.font_bold{font_size: 13}
    }
    let StepReason = Label{
        width: 204 height: Fit
        draw_text.color: mod.tokens.text
        draw_text.text_style: theme.font_bold
    }

    mod.widgets.OperationsPanelBase = #(OperationsPanel::register_widget(vm))
    mod.widgets.OperationsPanel = set_type_default() do mod.widgets.OperationsPanelBase{
        width: Fill height: Fill
        flow: Down spacing: 12
        padding: Inset{left: 24 right: 24 top: 16 bottom: 14}
        draw_bg.color: mod.tokens.bg
        View{
            width: Fill height: Fit flow: Down spacing: 5
            View{
                width: Fill height: Fit flow: Right spacing: 10
                align: Align{y: 0.5}
                collection_title := Label{
                    width: Fill height: Fit
                    text: "Collection status"
                    draw_text.color: mod.tokens.text
                    draw_text.text_style: theme.font_title_m
                }
                refresh_busy := Label{
                    width: Fit height: Fit visible: false
                    text: "Reloading…"
                    draw_text.color: mod.tokens.info
                    draw_text.text_style: theme.font_body_s
                }
                ops_technical_details := mod.widgets.InspectorAction{
                    height: 34 text: "Technical details"
                }
                ops_back_to_summary := mod.widgets.InspectorAction{
                    height: 34 visible: false text: "Back to summary"
                    icon_walk: Walk{width: 14. height: 14.}
                    draw_icon +: {svg: crate_resource("makepad_widgets:resources/icons/back.svg")}
                }
                refresh_ops := mod.widgets.RefreshTab{
                    width: Fit height: 34
                    text: "Reload results"
                    padding: Inset{left: 14 right: 14 top: 0 bottom: 0}
                    draw_bg +: {
                        color: mod.tokens.surface_raised
                        color_hover: mod.tokens.surface_hover
                        color_down: mod.tokens.surface_selected
                        border_color: mod.tokens.border_strong
                        border_color_hover: mod.tokens.accent
                        border_color_down: mod.tokens.accent_strong
                        border_radius: theme.radius_s
                    }
                    draw_text +: {
                        color: mod.tokens.text
                        color_hover: mod.tokens.text_strong
                        color_down: mod.tokens.text_strong
                        text_style: theme.font_body_m
                    }
                }
            }
            ops_summary_header := View{
                width: Fill height: Fit flow: Down spacing: 5
                ops_summary_status := CheckNote{}
                ops_summary_notice := CheckNote{
                    text: "Waiting for saved results…"
                    draw_text.color: mod.tokens.warning
                }
            }
            ops_checks_summary := Label{
                width: Fill height: Fit visible: false
                draw_text.color: mod.tokens.text_muted
                draw_text.text_style: theme.font_body_s
            }
        }
        ops_summary := ScrollYView{
            width: Fill height: Fill flow: Down spacing: 12
            padding: Inset{right: 8 bottom: 8}
            ops_summary_data := View{
                width: Fill height: Fit visible: false
                flow: Down spacing: 16
                View{
                    width: Fill height: Fit flow: Right spacing: 12
                    CheckCard{
                        CheckCaption{text: "Incomplete"}
                        ops_incomplete_count := CheckValue{draw_text.color: mod.tokens.warning}
                        ops_incomplete_note := CheckExplanation{}
                    }
                    CheckCard{
                        CheckCaption{text: "Skipped on purpose"}
                        ops_skipped_count := CheckValue{draw_text.color: mod.tokens.info}
                        ops_skipped_note := CheckExplanation{}
                    }
                    CheckCard{
                        CheckCaption{text: "Checked successfully"}
                        ops_success_count := CheckValue{draw_text.color: mod.tokens.accent}
                        ops_success_note := CheckExplanation{}
                    }
                }
                ops_next_steps := RoundedView{
                    width: Fill height: Fit flow: Down spacing: 2
                    padding: Inset{left: 18 right: 18 top: 6 bottom: 8}
                    draw_bg.color: mod.tokens.surface
                    draw_bg.border_color: mod.tokens.border
                    draw_bg.border_radius: theme.radius_s
                    StepRow{
                        CheckCaption{width: 92 padding: theme.mspace_1 text: "Checks"}
                        CheckCaption{width: 204 padding: theme.mspace_1 text: "Why they’re incomplete"}
                        CheckCaption{padding: theme.mspace_1 text: "What to do"}
                    }
                    SolidView{width: Fill height: 1 draw_bg.color: mod.tokens.border}
                    ops_denied := StepRow{
                        ops_denied_count := StepCount{}
                        StepReason{text: "Access denied"}
                        CheckNote{text: "Ask an administrator to check the inventory’s read permissions."}
                    }
                    ops_setup := StepRow{
                        ops_setup_count := StepCount{}
                        StepReason{text: "Setup required"}
                        CheckNote{text: "Confirm you use the service before asking an administrator to set it up."}
                    }
                    ops_unavailable := StepRow{
                        ops_unavailable_count := StepCount{}
                        StepReason{text: "Access unavailable"}
                        CheckNote{text: "Ask the account owner whether this service is available in the region."}
                    }
                    ops_unsupported := StepRow{
                        ops_unsupported_count := StepCount{}
                        StepReason{text: "Check not supported"}
                        CheckNote{text: "Check the service directly if you need this information."}
                    }
                    ops_connection := StepRow{
                        ops_connection_count := StepCount{}
                        StepReason{text: "Could not connect"}
                        CheckNote{text: "Ask your network team to check whether the service address can be found."}
                    }
                    ops_failed_partial := StepRow{
                        ops_failed_partial_count := StepCount{}
                        StepReason{text: "Failed or partial"}
                        CheckNote{text: "Ask the inventory owner to run these checks again."}
                    }
                    ops_no_result := StepRow{
                        ops_no_result_count := StepCount{}
                        StepReason{text: "No result available"}
                        CheckNote{text: "Ask the inventory owner why these checks returned no information."}
                    }
                }
                ops_deployed_note := CheckNote{
                    visible: false
                    text: "Inventory only shows deployed resources. Checks can also cover services with no deployed resources."
                }
            }
        }
        ops_details := TechnicalResults{visible: false}
    }
}
