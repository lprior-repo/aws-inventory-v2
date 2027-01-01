use super::{DrawCoverageRing, DrawOverviewBar, OverviewBar, OverviewPanel, OverviewRing};
use makepad_widgets::{ScriptApply, ScriptMod, ScriptNew, ScriptValue, ScriptVm, WidgetRegister};

makepad_widgets::script_mod! {
    use mod.prelude.widgets.*
    use mod.widgets.*

    mod.draw.DrawOverviewBar = mod.std.set_type_default() do #(DrawOverviewBar::script_shader(vm)){
        ..mod.draw.DrawQuad
        pixel: fn(){
            let along = mix(self.pos.x, 1.0 - self.pos.y, self.vertical)
            let length_px = mix(self.rect_size.x, self.rect_size.y, self.vertical)
            let cover = clamp((self.fill - along) * length_px + 0.5, 0.0, 1.0)
            let track = vec3(0.094, 0.196, 0.247)
            let colour = mix(track, vec3(self.tint.x, self.tint.y, self.tint.z), cover)
            return Pal.premul(vec4(colour, 1.0))
        }
    }

    mod.draw.DrawCoverageRing = mod.std.set_type_default() do #(DrawCoverageRing::script_shader(vm)){
        ..mod.draw.DrawQuad
        pixel: fn(){
            let v = self.pos * self.rect_size - self.rect_size * 0.5
            let radius = length(v)
            let turn = fract(atan2(v.x, -v.y) / 6.2831853)
            let band = clamp(4.0 - abs(radius - 40.0) + 0.5, 0.0, 1.0)
            let lit = clamp((self.fraction - turn) * 4096.0, 0.0, 1.0)
            let colour = mix(vec3(0.106, 0.212, 0.267), vec3(0.333, 0.851, 0.796), lit)
            return Pal.premul(vec4(colour, band))
        }
    }

    mod.widgets.OverviewBarBase = #(OverviewBar::register_widget(vm))
    mod.widgets.OverviewBar = set_type_default() do mod.widgets.OverviewBarBase{
        width: Fill height: 4
        draw_bar: mod.draw.DrawOverviewBar{}
    }

    mod.widgets.OverviewRingBase = #(OverviewRing::register_widget(vm))
    mod.widgets.OverviewRing = set_type_default() do mod.widgets.OverviewRingBase{
        width: 96 height: 96
        draw_ring: mod.draw.DrawCoverageRing{}
    }

    mod.widgets.OverviewRowButton = ButtonFlatter{
        width: Fill height: Fill
        text: ""
        draw_bg +: {
            color: mod.tokens.border_subtle
            color_hover: mod.tokens.surface_raised
            color_down: mod.tokens.surface_hover
            color_focus: mod.tokens.border_subtle
            border_color: mod.tokens.border_subtle
            border_color_hover: mod.tokens.border_strong
            border_color_down: mod.tokens.accent
            border_color_focus: mod.tokens.border_subtle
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

    let OverviewRow = View{width: Fill height: 33 flow: Overlay cursor: MouseCursor.Hand}
    let OverviewRowFace = View{
        width: Fill height: Fill
        flow: Down spacing: 3
        align: Align{y: 0.5}
        padding: Inset{left: 10 right: 10 top: 0 bottom: 0}
    }
    let OverviewRowLine = View{
        width: Fill height: 20
        flow: Right spacing: 8
        align: Align{y: 0.5}
    }
    let OverviewName = Label{
        width: Fill height: Fit max_lines: 1 text_overflow: Ellipsis
        text: ""
        draw_text.color: mod.tokens.text_bright
        draw_text.text_style: theme.font_body_s
    }
    let OverviewCount = Label{
        width: Fit height: Fit max_lines: 1
        text: ""
        draw_text.color: mod.tokens.text
        draw_text.text_style: theme.font_bold
    }
    let OverviewCaption = Label{
        width: Fit height: Fit max_lines: 1
        text: ""
        draw_text.color: mod.tokens.text_subtle
        draw_text.text_style: theme.font_body_s
    }
    let OverviewColumn = View{
        width: Fill height: Fit
        flow: Down spacing: 5
        align: Align{x: 0.5 y: 0.0}
    }

    let OverviewCard = RoundedView{
        width: Fill height: Fit
        flow: Down spacing: 6
        padding: Inset{left: 14 right: 12 top: 11 bottom: 11}
        draw_bg.color: mod.tokens.surface
        draw_bg.border_color: mod.tokens.surface_hover
        draw_bg.border_radius: theme.radius_s
    }
    let OverviewCardCaption = Label{
        width: Fill height: Fit max_lines: 1 text_overflow: Ellipsis
        text: ""
        draw_text.color: mod.tokens.text_subtle
        draw_text.text_style: theme.font_bold{font_size: theme.type_label_s_size}
    }
    let OverviewCardHead = View{
        width: Fill height: Fit
        flow: Right spacing: 6
        align: Align{y: 0.5}
    }
    let OverviewCardValue = Label{
        width: Fill height: Fit max_lines: 1
        text: "—"
        draw_text.color: mod.tokens.text
        draw_text.text_style: theme.font_bold{font_size: 17}
    }
    let DeploymentFigure = View{
        width: Fill height: Fit flow: Down spacing: 3
    }
    let DeploymentLabel = Label{
        width: Fill height: Fit
        draw_text.color: mod.tokens.text_secondary
        draw_text.text_style: theme.font_body_s
    }
    let DeploymentValue = OverviewCardValue{
        draw_text.text_style: theme.font_bold{font_size: 23}
    }
    let OverviewList = RoundedView{
        width: Fill height: Fit
        flow: Down spacing: 6
        padding: Inset{left: 12 right: 12 top: 12 bottom: 12}
        draw_bg.color: mod.tokens.border_subtle
        draw_bg.border_color: mod.tokens.surface_raised
        draw_bg.border_radius: theme.radius_s
    }

    mod.widgets.OverviewPanelBase = #(OverviewPanel::register_widget(vm))
    mod.widgets.OverviewPanel = set_type_default() do mod.widgets.OverviewPanelBase{
        width: Fill height: Fill
        flow: Down spacing: 12
        padding: Inset{left: 24 right: 24 top: 14 bottom: 14}
        draw_bg.color: mod.tokens.bg
        View{
            width: Fill height: Fit flow: Right align: Align{y: 0.5}
            Label{
                width: Fill height: Fit
                text: "Overview"
                draw_text.color: mod.tokens.text
                draw_text.text_style: theme.font_title_m
            }
            overview_name_toggle := mod.widgets.InspectorAction{height: 30 text: "Show name breakdown"}
        }
        overview_scroll := ScrollYView{
            width: Fill height: Fill
            flow: Down spacing: 12
            RoundedView{
                width: Fill height: Fit flow: Down spacing: 7
                padding: Inset{left: 18 right: 18 top: 14 bottom: 14}
                draw_bg.color: mod.tokens.surface
                draw_bg.border_color: mod.tokens.border
                draw_bg.border_size: 1.0
                draw_bg.border_radius: theme.radius_s
                View{
                    width: Fill height: Fit flow: Right spacing: 18
                    DeploymentFigure{
                        width: 212
                        DeploymentLabel{text: "Resources" draw_text.color: mod.tokens.text draw_text.text_style: theme.font_bold}
                        overview_deployed_count := DeploymentValue{draw_text.color: mod.tokens.accent draw_text.text_style: theme.font_bold{font_size: 26}}
                        DeploymentLabel{text: "Deployed, before filters"}
                    }
                    overview_metadata := DeploymentFigure{
                        DeploymentLabel{text: "Metadata" draw_text.color: mod.tokens.text draw_text.text_style: theme.font_bold}
                        overview_metadata_count := OverviewCardValue{draw_text.color: mod.tokens.text_secondary}
                        overview_data_note := DeploymentLabel{text: "Versions, settings and defaults describe what’s already in your account. They aren’t separate deployed resources."}
                    }
                }
                overview_unverified := DeploymentLabel{visible: false text: ""}
                overview_unreadable := DeploymentLabel{visible: false text: ""}
                overview_names := View{
                    width: Fill height: Fit flow: Down spacing: 8 visible: false
                    SolidView{width: Fill height: 1 draw_bg.color: mod.tokens.border}
                    View{
                        width: Fill height: Fit flow: Right spacing: 18 align: Align{y: 0.5}
                        DeploymentFigure{
                            DeploymentLabel{text: "ID part starts with awsi-bench-"}
                            overview_benchmark_count := OverviewCardValue{}
                        }
                        DeploymentFigure{
                            DeploymentLabel{text: "Other resource IDs"}
                            overview_without_benchmarks := OverviewCardValue{}
                        }
                        overview_normal := mod.widgets.InspectorAction{height: 30 text: "Hide awsi-bench-"}
                    }
                    DeploymentLabel{text: "Both groups are deployed. The prefix can appear at the start of an ID or immediately after a colon or slash."}
                }
            }
            View{
                width: Fill height: Fit flow: Flow.Right{wrap: true} spacing: 4 align: Align{y: 0.5}
                Label{
                    width: Fit height: Fit
                    text: "Show"
                    draw_text.color: mod.tokens.text
                    draw_text.text_style: theme.font_bold
                }
                overview_deployed := ButtonFlatter{width: Fit height: 28 text: "Resources"}
                overview_excluded := ButtonFlatter{width: Fit height: 28 text: "Metadata"}
                overview_unknown := ButtonFlatter{visible: false width: Fit height: 28 text: "Unclassified"}
                overview_reset := ButtonFlatter{width: Fit height: 28 text: "Clear filters"}
            }
            overview_scope := Label{
                width: Fill height: Fit max_lines: 1 text_overflow: Ellipsis
                text: "Loading inventory…"
                draw_text.color: mod.tokens.text_subtle
                draw_text.text_style: theme.font_body_s
            }
            View{
                width: Fill height: Fit
                flow: Right spacing: 10
                OverviewCard{OverviewCardHead{mod.widgets.IconCube{} overview_class := OverviewCardCaption{text: "RESOURCES"}} overview_total := OverviewCardValue{}}
                OverviewCard{OverviewCardHead{mod.widgets.IconStack{} OverviewCardCaption{text: "ACCOUNTS"}} overview_accounts := OverviewCardValue{}}
                OverviewCard{OverviewCardHead{mod.widgets.IconPin{} OverviewCardCaption{text: "REGIONS"}} overview_regions := OverviewCardValue{}}
                OverviewCard{OverviewCardHead{mod.widgets.IconGrid{} OverviewCardCaption{text: "KINDS"}} overview_kinds := OverviewCardValue{}}
                OverviewCard{OverviewCardHead{mod.widgets.IconTag{} OverviewCardCaption{text: "UNTAGGED"}} overview_untagged := OverviewCardValue{}}
                overview_isolated_card := OverviewCard{OverviewCardHead{mod.widgets.IconUnlink{} OverviewCardCaption{text: "ISOLATED"}} overview_isolated := OverviewCardValue{text: "—"}}
            }
            overview_empty := Label{
                width: Fill height: Fit visible: false
                text: "No matching resources"
                draw_text.color: mod.tokens.text_subtle
                draw_text.text_style: theme.font_body_s
            }
            overview_breakdown := View{
                width: Fill height: Fit
                flow: Right spacing: 14
                align: Align{y: 0.0}
                OverviewList{
                    Label{width: Fill height: Fit text: "KINDS" draw_text.color: mod.tokens.text_subtle draw_text.text_style: theme.font_bold{font_size: theme.type_label_s_size}}
                    overview_kind_0_row := OverviewRow{
                        overview_kind_0 := mod.widgets.OverviewRowButton{}
                        OverviewRowFace{
                            OverviewRowLine{
                                overview_kind_0_name := OverviewName{}
                                overview_kind_0_count := OverviewCount{}
                            }
                            overview_kind_0_bar := mod.widgets.OverviewBar{}
                        }
                    }
                    overview_kind_1_row := OverviewRow{
                        overview_kind_1 := mod.widgets.OverviewRowButton{}
                        OverviewRowFace{
                            OverviewRowLine{
                                overview_kind_1_name := OverviewName{}
                                overview_kind_1_count := OverviewCount{}
                            }
                            overview_kind_1_bar := mod.widgets.OverviewBar{}
                        }
                    }
                    overview_kind_2_row := OverviewRow{
                        overview_kind_2 := mod.widgets.OverviewRowButton{}
                        OverviewRowFace{
                            OverviewRowLine{
                                overview_kind_2_name := OverviewName{}
                                overview_kind_2_count := OverviewCount{}
                            }
                            overview_kind_2_bar := mod.widgets.OverviewBar{}
                        }
                    }
                    overview_kind_3_row := OverviewRow{
                        overview_kind_3 := mod.widgets.OverviewRowButton{}
                        OverviewRowFace{
                            OverviewRowLine{
                                overview_kind_3_name := OverviewName{}
                                overview_kind_3_count := OverviewCount{}
                            }
                            overview_kind_3_bar := mod.widgets.OverviewBar{}
                        }
                    }
                    overview_kind_4_row := OverviewRow{
                        overview_kind_4 := mod.widgets.OverviewRowButton{}
                        OverviewRowFace{
                            OverviewRowLine{
                                overview_kind_4_name := OverviewName{}
                                overview_kind_4_count := OverviewCount{}
                            }
                            overview_kind_4_bar := mod.widgets.OverviewBar{}
                        }
                    }
                    overview_kind_5_row := OverviewRow{
                        overview_kind_5 := mod.widgets.OverviewRowButton{}
                        OverviewRowFace{
                            OverviewRowLine{
                                overview_kind_5_name := OverviewName{}
                                overview_kind_5_count := OverviewCount{}
                            }
                            overview_kind_5_bar := mod.widgets.OverviewBar{}
                        }
                    }
                    overview_kind_6_row := OverviewRow{
                        overview_kind_6 := mod.widgets.OverviewRowButton{}
                        OverviewRowFace{
                            OverviewRowLine{
                                overview_kind_6_name := OverviewName{}
                                overview_kind_6_count := OverviewCount{}
                            }
                            overview_kind_6_bar := mod.widgets.OverviewBar{}
                        }
                    }
                    overview_kind_7_row := OverviewRow{
                        overview_kind_7 := mod.widgets.OverviewRowButton{}
                        OverviewRowFace{
                            OverviewRowLine{
                                overview_kind_7_name := OverviewName{}
                                overview_kind_7_count := OverviewCount{}
                            }
                            overview_kind_7_bar := mod.widgets.OverviewBar{}
                        }
                    }
                }
                View{
                    width: Fill height: Fit flow: Down spacing: 12
                    OverviewList{
                        Label{width: Fill height: Fit text: "ACCOUNTS" draw_text.color: mod.tokens.text_subtle draw_text.text_style: theme.font_bold{font_size: theme.type_label_s_size}}
                        overview_account_0_row := OverviewRow{
                            overview_account_0 := mod.widgets.OverviewRowButton{}
                            OverviewRowFace{
                                OverviewRowLine{
                                    overview_account_0_name := OverviewName{}
                                    overview_account_0_count := OverviewCount{}
                                }
                                overview_account_0_bar := mod.widgets.OverviewBar{}
                            }
                        }
                        overview_account_1_row := OverviewRow{
                            overview_account_1 := mod.widgets.OverviewRowButton{}
                            OverviewRowFace{
                                OverviewRowLine{
                                    overview_account_1_name := OverviewName{}
                                    overview_account_1_count := OverviewCount{}
                                }
                                overview_account_1_bar := mod.widgets.OverviewBar{}
                            }
                        }
                        overview_account_2_row := OverviewRow{
                            overview_account_2 := mod.widgets.OverviewRowButton{}
                            OverviewRowFace{
                                OverviewRowLine{
                                    overview_account_2_name := OverviewName{}
                                    overview_account_2_count := OverviewCount{}
                                }
                                overview_account_2_bar := mod.widgets.OverviewBar{}
                            }
                        }
                        overview_account_3_row := OverviewRow{
                            overview_account_3 := mod.widgets.OverviewRowButton{}
                            OverviewRowFace{
                                OverviewRowLine{
                                    overview_account_3_name := OverviewName{}
                                    overview_account_3_count := OverviewCount{}
                                }
                                overview_account_3_bar := mod.widgets.OverviewBar{}
                            }
                        }
                        overview_account_4_row := OverviewRow{
                            overview_account_4 := mod.widgets.OverviewRowButton{}
                            OverviewRowFace{
                                OverviewRowLine{
                                    overview_account_4_name := OverviewName{}
                                    overview_account_4_count := OverviewCount{}
                                }
                                overview_account_4_bar := mod.widgets.OverviewBar{}
                            }
                        }
                        overview_account_5_row := OverviewRow{
                            overview_account_5 := mod.widgets.OverviewRowButton{}
                            OverviewRowFace{
                                OverviewRowLine{
                                    overview_account_5_name := OverviewName{}
                                    overview_account_5_count := OverviewCount{}
                                }
                                overview_account_5_bar := mod.widgets.OverviewBar{}
                            }
                        }
                        overview_account_6_row := OverviewRow{
                            overview_account_6 := mod.widgets.OverviewRowButton{}
                            OverviewRowFace{
                                OverviewRowLine{
                                    overview_account_6_name := OverviewName{}
                                    overview_account_6_count := OverviewCount{}
                                }
                                overview_account_6_bar := mod.widgets.OverviewBar{}
                            }
                        }
                        overview_account_7_row := OverviewRow{
                            overview_account_7 := mod.widgets.OverviewRowButton{}
                            OverviewRowFace{
                                OverviewRowLine{
                                    overview_account_7_name := OverviewName{}
                                    overview_account_7_count := OverviewCount{}
                                }
                                overview_account_7_bar := mod.widgets.OverviewBar{}
                            }
                        }
                    }
                    OverviewList{
                        Label{width: Fill height: Fit text: "REGIONS" draw_text.color: mod.tokens.text_subtle draw_text.text_style: theme.font_bold{font_size: theme.type_label_s_size}}
                        overview_region_0_row := OverviewRow{
                            overview_region_0 := mod.widgets.OverviewRowButton{}
                            OverviewRowFace{
                                OverviewRowLine{
                                    overview_region_0_name := OverviewName{}
                                    overview_region_0_count := OverviewCount{}
                                }
                                overview_region_0_bar := mod.widgets.OverviewBar{}
                            }
                        }
                        overview_region_1_row := OverviewRow{
                            overview_region_1 := mod.widgets.OverviewRowButton{}
                            OverviewRowFace{
                                OverviewRowLine{
                                    overview_region_1_name := OverviewName{}
                                    overview_region_1_count := OverviewCount{}
                                }
                                overview_region_1_bar := mod.widgets.OverviewBar{}
                            }
                        }
                        overview_region_2_row := OverviewRow{
                            overview_region_2 := mod.widgets.OverviewRowButton{}
                            OverviewRowFace{
                                OverviewRowLine{
                                    overview_region_2_name := OverviewName{}
                                    overview_region_2_count := OverviewCount{}
                                }
                                overview_region_2_bar := mod.widgets.OverviewBar{}
                            }
                        }
                        overview_region_3_row := OverviewRow{
                            overview_region_3 := mod.widgets.OverviewRowButton{}
                            OverviewRowFace{
                                OverviewRowLine{
                                    overview_region_3_name := OverviewName{}
                                    overview_region_3_count := OverviewCount{}
                                }
                                overview_region_3_bar := mod.widgets.OverviewBar{}
                            }
                        }
                        overview_region_4_row := OverviewRow{
                            overview_region_4 := mod.widgets.OverviewRowButton{}
                            OverviewRowFace{
                                OverviewRowLine{
                                    overview_region_4_name := OverviewName{}
                                    overview_region_4_count := OverviewCount{}
                                }
                                overview_region_4_bar := mod.widgets.OverviewBar{}
                            }
                        }
                        overview_region_5_row := OverviewRow{
                            overview_region_5 := mod.widgets.OverviewRowButton{}
                            OverviewRowFace{
                                OverviewRowLine{
                                    overview_region_5_name := OverviewName{}
                                    overview_region_5_count := OverviewCount{}
                                }
                                overview_region_5_bar := mod.widgets.OverviewBar{}
                            }
                        }
                        overview_region_6_row := OverviewRow{
                            overview_region_6 := mod.widgets.OverviewRowButton{}
                            OverviewRowFace{
                                OverviewRowLine{
                                    overview_region_6_name := OverviewName{}
                                    overview_region_6_count := OverviewCount{}
                                }
                                overview_region_6_bar := mod.widgets.OverviewBar{}
                            }
                        }
                        overview_region_7_row := OverviewRow{
                            overview_region_7 := mod.widgets.OverviewRowButton{}
                            OverviewRowFace{
                                OverviewRowLine{
                                    overview_region_7_name := OverviewName{}
                                    overview_region_7_count := OverviewCount{}
                                }
                                overview_region_7_bar := mod.widgets.OverviewBar{}
                            }
                        }
                    }
                }
                OverviewList{
                    View{
                        width: Fill height: Fit flow: Right align: Align{y: 0.5}
                        Label{width: Fill height: Fit text: "TOP TAGS" draw_text.color: mod.tokens.text_subtle draw_text.text_style: theme.font_bold{font_size: theme.type_label_s_size}}
                        overview_browse_tags := ButtonFlatter{width: Fit height: 26 text: "Browse tags ›" draw_text.color: mod.tokens.text_link}
                    }
                    overview_no_tags := OverviewCaption{text: "No tags observed"}
                    overview_tag_0_row := OverviewRow{
                        overview_tag_0 := mod.widgets.OverviewRowButton{}
                        OverviewRowFace{
                            OverviewRowLine{
                                overview_tag_0_name := OverviewName{}
                                overview_tag_0_count := OverviewCount{}
                            }
                            overview_tag_0_bar := mod.widgets.OverviewBar{}
                        }
                    }
                    overview_tag_1_row := OverviewRow{
                        overview_tag_1 := mod.widgets.OverviewRowButton{}
                        OverviewRowFace{
                            OverviewRowLine{
                                overview_tag_1_name := OverviewName{}
                                overview_tag_1_count := OverviewCount{}
                            }
                            overview_tag_1_bar := mod.widgets.OverviewBar{}
                        }
                    }
                    overview_tag_2_row := OverviewRow{
                        overview_tag_2 := mod.widgets.OverviewRowButton{}
                        OverviewRowFace{
                            OverviewRowLine{
                                overview_tag_2_name := OverviewName{}
                                overview_tag_2_count := OverviewCount{}
                            }
                            overview_tag_2_bar := mod.widgets.OverviewBar{}
                        }
                    }
                    overview_tag_3_row := OverviewRow{
                        overview_tag_3 := mod.widgets.OverviewRowButton{}
                        OverviewRowFace{
                            OverviewRowLine{
                                overview_tag_3_name := OverviewName{}
                                overview_tag_3_count := OverviewCount{}
                            }
                            overview_tag_3_bar := mod.widgets.OverviewBar{}
                        }
                    }
                    overview_tag_4_row := OverviewRow{
                        overview_tag_4 := mod.widgets.OverviewRowButton{}
                        OverviewRowFace{
                            OverviewRowLine{
                                overview_tag_4_name := OverviewName{}
                                overview_tag_4_count := OverviewCount{}
                            }
                            overview_tag_4_bar := mod.widgets.OverviewBar{}
                        }
                    }
                    overview_tag_5_row := OverviewRow{
                        overview_tag_5 := mod.widgets.OverviewRowButton{}
                        OverviewRowFace{
                            OverviewRowLine{
                                overview_tag_5_name := OverviewName{}
                                overview_tag_5_count := OverviewCount{}
                            }
                            overview_tag_5_bar := mod.widgets.OverviewBar{}
                        }
                    }
                    overview_tag_6_row := OverviewRow{
                        overview_tag_6 := mod.widgets.OverviewRowButton{}
                        OverviewRowFace{
                            OverviewRowLine{
                                overview_tag_6_name := OverviewName{}
                                overview_tag_6_count := OverviewCount{}
                            }
                            overview_tag_6_bar := mod.widgets.OverviewBar{}
                        }
                    }
                    overview_tag_7_row := OverviewRow{
                        overview_tag_7 := mod.widgets.OverviewRowButton{}
                        OverviewRowFace{
                            OverviewRowLine{
                                overview_tag_7_name := OverviewName{}
                                overview_tag_7_count := OverviewCount{}
                            }
                            overview_tag_7_bar := mod.widgets.OverviewBar{}
                        }
                    }
                }

            }
            overview_history := View{
                width: Fill height: Fit
                flow: Right spacing: 14
                OverviewCard{
                    width: Fill height: Fit flow: Down spacing: 6
                    Label{width: Fill height: Fit text: "TAG COVERAGE" draw_text.color: mod.tokens.text_subtle draw_text.text_style: theme.font_bold{font_size: theme.type_label_s_size}}
                    View{
                        width: Fill height: 96
                        flow: Overlay
                        align: Align{x: 0.5 y: 0.5}
                        new_batch: true
                        overview_coverage := mod.widgets.OverviewRing{}
                        overview_coverage_label := OverviewCardValue{width: Fit text: "—"}
                    }
                    overview_coverage_note := Label{
                        width: Fill height: Fit max_lines: 2
                        text: ""
                        draw_text.color: mod.tokens.text_muted
                        draw_text.text_style: theme.font_body_s
                    }
                }
                OverviewCard{
                    width: Fill height: Fit flow: Down spacing: 10
                    Label{width: Fill height: Fit text: "FIRST SEEN" draw_text.color: mod.tokens.text_subtle draw_text.text_style: theme.font_bold{font_size: theme.type_label_s_size}}
                    View{
                        width: Fill height: Fit flow: Right spacing: 6
                        align: Align{y: 1.0}
                        new_batch: true
                        OverviewColumn{
                            overview_first_0_count := OverviewCount{}
                            overview_first_0 := mod.widgets.OverviewBar{width: 22 height: 72}
                            OverviewCaption{text: "≤ 7d"}
                        }
                        OverviewColumn{
                            overview_first_1_count := OverviewCount{}
                            overview_first_1 := mod.widgets.OverviewBar{width: 22 height: 72}
                            OverviewCaption{text: ">7–30d"}
                        }
                        OverviewColumn{
                            overview_first_2_count := OverviewCount{}
                            overview_first_2 := mod.widgets.OverviewBar{width: 22 height: 72}
                            OverviewCaption{text: ">30–90d"}
                        }
                        OverviewColumn{
                            overview_first_3_count := OverviewCount{}
                            overview_first_3 := mod.widgets.OverviewBar{width: 22 height: 72}
                            OverviewCaption{text: ">90–365d"}
                        }
                        OverviewColumn{
                            overview_first_4_count := OverviewCount{}
                            overview_first_4 := mod.widgets.OverviewBar{width: 22 height: 72}
                            OverviewCaption{text: ">365d"}
                        }
                    }
                    overview_first_coverage := Label{
                        width: Fill height: Fit max_lines: 2
                        text: ""
                        draw_text.color: mod.tokens.text_muted
                        draw_text.text_style: theme.font_body_s
                    }
                }
                OverviewCard{
                    width: Fill height: Fit flow: Down spacing: 10
                    Label{width: Fill height: Fit text: "LAST CHANGED" draw_text.color: mod.tokens.text_subtle draw_text.text_style: theme.font_bold{font_size: theme.type_label_s_size}}
                    View{
                        width: Fill height: Fit flow: Right spacing: 6
                        align: Align{y: 1.0}
                        new_batch: true
                        OverviewColumn{
                            overview_changed_0_count := OverviewCount{}
                            overview_changed_0 := mod.widgets.OverviewBar{width: 22 height: 72}
                            OverviewCaption{text: "≤ 1d"}
                        }
                        OverviewColumn{
                            overview_changed_1_count := OverviewCount{}
                            overview_changed_1 := mod.widgets.OverviewBar{width: 22 height: 72}
                            OverviewCaption{text: ">1–7d"}
                        }
                        OverviewColumn{
                            overview_changed_2_count := OverviewCount{}
                            overview_changed_2 := mod.widgets.OverviewBar{width: 22 height: 72}
                            OverviewCaption{text: ">7–30d"}
                        }
                        OverviewColumn{
                            overview_changed_3_count := OverviewCount{}
                            overview_changed_3 := mod.widgets.OverviewBar{width: 22 height: 72}
                            OverviewCaption{text: ">30d"}
                        }
                    }
                    overview_changed_coverage := Label{
                        width: Fill height: Fit max_lines: 2
                        text: ""
                        draw_text.color: mod.tokens.text_muted
                        draw_text.text_style: theme.font_body_s
                    }
                }
            }
        }
    }
}
