use makepad_widgets::*;

use crate::app::App;

script_mod! {
    use mod.prelude.widgets.*
    use mod.widgets.*

    let WorkspaceTab = ViewTab{
        height: 34
        padding: Inset{left: 12 right: 12 top: 0 bottom: 0}
        draw_bg +: {
            color: #182438
            color_hover: #223653
            color_down: #2a4669
            border_color: #2b3a52
            border_radius: 8
        }
        draw_text.color: #abbcce
    }

    startup() do #(App::script_component(vm)){
        ui: Root{
            main_window := Window{
                window.title: "Inventory Operations"
                window.inner_size: vec2(1440, 900)
                pass.clear_color: #071522
                body +: {
                    width: Fill height: Fill
                    flow: Down spacing: 0
                    padding: 0
                    margin: 0


                    CachedView{width: Fill height: 62
                        SolidView{
                            width: Fill height: 62
                            flow: Right spacing: 14
                            align: Align{y: 0.5}
                            padding: Inset{left: 22 right: 22}
                            draw_bg.color: #111a2b
                            RoundedView{
                                width: 32 height: 32 align: Align{x: 0.5 y: 0.5}
                                draw_bg.color: #263d66
                                draw_bg.border_radius: 9
                                Label{text: "I" draw_text.color: #e2efff draw_text.text_style: theme.font_bold}
                            }
                            brand_title := Label{
                                width: Fit height: Fit
                                text: "Inventory Operations"
                                draw_text.color: #eef5ff
                                draw_text.text_style: theme.font_bold{font_size: 13}
                            }
                            View{width: 1 height: 22 show_bg: true draw_bg.color: #2b3a52}
                            View{
                                width: Fit height: Fit flow: Right spacing: 4
                                fleet_tab := WorkspaceTab{text: "Fleet"}
                                table_tab := WorkspaceTab{text: "Inventory"}
                                graph_tab := WorkspaceTab{text: "Topology"}
                                estate_tab := WorkspaceTab{text: "Estate"}
                                map_focus := WorkspaceTab{visible: false text: "Map focus"}
                                investigate_tab := WorkspaceTab{text: "Investigation"}
                                saved_tab := WorkspaceTab{text: "Saved views"}
                            }
                            Filler{}
                            locate_resource := WorkspaceTab{text: "Find resource   Ctrl K"}
                            summary := Label{visible: false text: ""}
                        }
                    }
                    scene_motion := SolidView{width: Fill height: 2 draw_bg.color: #233044}

                    ops_workspace := View{
                        width: Fill height: Fill
                        visible: false
                        ops_panel := mod.widgets.OperationsPanel{}
                    }
                    investigation_workspace := View{
                        width: Fill height: Fill
                        visible: false
                        investigation_panel := mod.widgets.InvestigationPanel{}
                    }
                    saved_workspace := View{
                        width: Fill height: Fill
                        visible: false
                        saved_panel := mod.widgets.WorkflowPanel{}
                    }
                    inventory_workspace := View{
                        width: Fill height: Fill
                        flow: Down spacing: 0
                        explorer_header := SolidView{
                            width: Fill height: Fit
                            flow: Right spacing: 16 align: Align{y: 0.5}
                            padding: Inset{left: 24 right: 24 top: 8 bottom: 8}
                            draw_bg.color: #0b1c29
                            Label{
                                text: "Resource explorer"
                                draw_text.color: #e8f2ff
                                draw_text.text_style: theme.font_title_s
                            }
                            Filler{}
                        fleet_metrics := View{
                            width: Fit height: Fit
                            flow: Right spacing: 8
                            RoundedView{
                                width: 88 height: Fit flow: Down spacing: 2
                                padding: Inset{left: 11 right: 8 top: 8 bottom: 6}
                                draw_bg.color: #122a39
                                draw_bg.border_color: #203d4c
                                draw_bg.border_radius: theme.radius_s
                                metric_accounts := mod.widgets.MetricValue{}
                                mod.widgets.MetricCaption{text: "ACCOUNTS"}
                            }
                            RoundedView{
                                width: 88 height: Fit flow: Down spacing: 2
                                padding: Inset{left: 11 right: 8 top: 8 bottom: 6}
                                draw_bg.color: #122a39
                                draw_bg.border_color: #203d4c
                                draw_bg.border_radius: theme.radius_s
                                metric_regions := mod.widgets.MetricValue{}
                                mod.widgets.MetricCaption{text: "REGIONS"}
                            }
                            RoundedView{
                                width: 88 height: Fit flow: Down spacing: 2
                                padding: Inset{left: 11 right: 8 top: 8 bottom: 6}
                                draw_bg.color: #122a39
                                draw_bg.border_color: #203d4c
                                draw_bg.border_radius: theme.radius_s
                                metric_services := mod.widgets.MetricValue{}
                                mod.widgets.MetricCaption{text: "SERVICES"}
                            }
                            RoundedView{
                                width: 88 height: Fit flow: Down spacing: 2
                                padding: Inset{left: 11 right: 8 top: 8 bottom: 6}
                                draw_bg.color: #122a39
                                draw_bg.border_color: #203d4c
                                draw_bg.border_radius: theme.radius_s
                                metric_resources := mod.widgets.MetricValue{}
                                mod.widgets.MetricCaption{text: "RESOURCES"}
                            }
                        }
                        }
                    SolidView{width: Fill height: 1 draw_bg.color: #214454}


                    View{
                        width: Fill height: Fill
                        flow: Right spacing: 0


                        facet_rail := SolidView{
                            width: 184 height: Fill
                            flow: Down spacing: theme.space_1
                            padding: Inset{left: theme.space_4, right: theme.space_3, top: theme.space_5, bottom: theme.space_4}
                            draw_bg.color: #0b1d2b
                            ScrollYView{
                            width: Fill height: Fill
                            flow: Down spacing: theme.space_1
                            account_heading := SectionLabel{text: "ACCOUNTS"}
                            View{
                                width: Fill height: 26 flow: Right spacing: 4 align: Align{y: 0.5}
                                all_mark := RailMark{}
                                all_button := FilterChip{text: "All"}
                            }
                            account_option_0_row := View{
                                width: Fill height: 26 flow: Right spacing: 4 align: Align{y: 0.5}
                                prod_mark := RailMark{}
                                prod_button := FilterChip{text: "prod"}
                            }
                            account_option_1_row := View{
                                width: Fill height: 26 flow: Right spacing: 4 align: Align{y: 0.5}
                                staging_mark := RailMark{}
                                staging_button := FilterChip{text: "staging"}
                            }
                            account_option_2_row := View{
                                width: Fill height: 26 flow: Right spacing: 4 align: Align{y: 0.5}
                                sandbox_mark := RailMark{}
                                sandbox_button := FilterChip{text: "sandbox"}
                            }

                            View{width: Fill height: theme.space_3}
                            region_heading := SectionLabel{text: "REGIONS"}
                            region_option_0_row := View{
                                width: Fill height: 26 flow: Right spacing: 4 align: Align{y: 0.5}
                                useast_mark := RailMark{}
                                useast_button := FilterChip{text: "us-east-1"}
                            }
                            region_option_1_row := View{
                                width: Fill height: 26 flow: Right spacing: 4 align: Align{y: 0.5}
                                euwest_mark := RailMark{}
                                euwest_button := FilterChip{text: "eu-west-1"}
                            }

                            View{width: Fill height: theme.space_3}
                            kind_heading := SectionLabel{text: "KINDS"}
                            kind_option_0_row := View{
                                width: Fill height: 26 flow: Right spacing: 4 align: Align{y: 0.5}
                                ec2_mark := RailMark{}
                                ec2_button := FilterChip{text: "ec2"}
                                ec2_count := Label{width: 16 height: Fit text: "" draw_text.color: theme.color_text_meta draw_text.text_style: theme.font_code}
                            }
                            kind_option_1_row := View{
                                width: Fill height: 26 flow: Right spacing: 4 align: Align{y: 0.5}
                                s3_mark := RailMark{}
                                s3_button := FilterChip{text: "s3"}
                                s3_count := Label{width: 16 height: Fit text: "" draw_text.color: theme.color_text_meta draw_text.text_style: theme.font_code}
                            }
                            kind_option_2_row := View{
                                width: Fill height: 26 flow: Right spacing: 4 align: Align{y: 0.5}
                                rds_mark := RailMark{}
                                rds_button := FilterChip{text: "rds"}
                                rds_count := Label{width: 16 height: Fit text: "" draw_text.color: theme.color_text_meta draw_text.text_style: theme.font_code}
                            }
                            kind_option_3_row := View{
                                width: Fill height: 26 flow: Right spacing: 4 align: Align{y: 0.5}
                                lambda_mark := RailMark{}
                                lambda_button := FilterChip{text: "lambda"}
                                lambda_count := Label{width: 16 height: Fit text: "" draw_text.color: theme.color_text_meta draw_text.text_style: theme.font_code}
                            }
                            View{width: Fill height: theme.space_3}
                            SectionLabel{text: "EXACT FILTERS"}
                            account_filter_input := mod.widgets.FilterInput{empty_text: "Account ID"}
                            region_filter_input := mod.widgets.FilterInput{empty_text: "Region"}
                            kind_filter_input := mod.widgets.FilterInput{empty_text: "Resource kind"}
                            SectionLabel{text: "EXACT TAG FILTER"}
                            tag_key_input := mod.widgets.FilterInput{empty_text: "Tag key"}
                            tag_value_input := mod.widgets.FilterInput{empty_text: "Tag value · blank ok"}
                            tag_value_exact := mod.widgets.RailCheck{text: "Match value"}
                            }
                            motion_toggle := mod.widgets.RailCheck{text: "Reduce motion"}
                            Label{
                                width: Fill height: Fit
                                text: "Alt ↑ / ↓ · Select resource"
                                draw_text.color: theme.color_text_placeholder
                                draw_text.text_style: theme.font_body_s
                            }
                        }


                        SolidView{
                            width: Fill height: Fill
                            flow: Down spacing: 0
                            draw_bg.color: #071522

                            View{
                                width: Fill height: 56
                                flow: Right spacing: theme.space_2
                                padding: Inset{left: theme.space_6, right: theme.space_5, top: theme.space_3, bottom: theme.space_2}
                                align: Align{y: 0.5}
                                inventory_workspace_title := Label{
                                    height: Fit
                                    text: "Inventory"
                                    draw_text.color: theme.color_text_hl
                                    draw_text.text_style: theme.font_title_s
                                }
                                table_status := Label{
                                    width: Fill height: Fit
                                    max_lines: 1
                                    text_overflow: Ellipsis
                                    text: ""
                                    draw_text.color: theme.color_text_meta
                                    draw_text.text_style: theme.font_body_s
                                }
                                estate_status := Label{
                                    width: Fill height: Fit
                                    visible: false
                                    max_lines: 1
                                    text_overflow: Ellipsis
                                    text: ""
                                    draw_text.color: theme.color_text_meta
                                    draw_text.text_style: theme.font_body_s
                                }
                                estate_open := mod.widgets.InspectorAction{visible: false text: "Open in Topology"}
                                estate_fit := mod.widgets.InspectorAction{visible: false text: "Fit"}
                                refresh_button := ViewTab{text: "Refresh"}
                                search_input := mod.widgets.FilterInput{width: 180 height: 28 empty_text: "Filter id or name"}
                            }

                            table_pane := View{
                                width: Fill height: Fill
                                flow: Down spacing: 0

                            SolidView{
                                width: Fill height: 34
                                flow: Right spacing: 0
                                padding: Inset{left: theme.space_6, right: theme.space_6, top: 0 bottom: 0}
                                align: Align{y: 0.5}
                                draw_bg.color: #0e2332
                                // Same cell structure as the table rows (sized View around a
                                // Fill-width label) so header text and row text share columns.
                                View{width: mod.widgets.cmdb_col_account height: Fit
                                    ColumnHead{width: Fill text: "ACCOUNT"}
                                }
                                View{width: mod.widgets.cmdb_col_region height: Fit
                                    ColumnHead{width: Fill text: "REGION"}
                                }
                                View{width: mod.widgets.cmdb_col_kind height: Fit
                                    ColumnHead{width: Fill text: "KIND"}
                                }
                                View{
                                    width: Fill height: Fit
                                    padding: Inset{right: 12}
                                    ColumnHead{width: Fill text: "ID"}
                                }
                                ColumnHead{width: Fill text: "NAME"}
                            }
                            SolidView{width: Fill height: 1 draw_bg.color: #214454}

                            View{
                                width: Fill height: Fill
                                table := mod.widgets.ResourceTable{}
                            }
                            }

                            graph_pane := View{
                                width: Fill height: Fill
                                visible: false
                                flow: Down spacing: theme.space_2
                                padding: Inset{left: theme.space_6, right: theme.space_6, top: theme.space_6, bottom: theme.space_6}
                            graph_host := View{
                                    width: Fill height: Fill
                                    flow: Down spacing: theme.space_2
                                    // Controls stay compact so the relationship canvas keeps
                                    // most of the pane; path/impact detail rows appear only
                                    // while a path endpoint or impact root is set.
                                    CachedView{
                                        width: Fill height: Fit flow: Down spacing: theme.space_1
                                        View{
                                            width: Fill height: Fit
                                            flow: Flow.Right{wrap: true} spacing: 8
                                            align: Align{y: 0.5}
                                            // Path/impact overlays hide only the neighborhood
                                            // filters; Fit and Trace stay usable on any graph.
                                            map_filters := View{
                                                width: Fit height: Fit
                                                flow: Right spacing: 8
                                                align: Align{y: 0.5}
                                                map_back := mod.widgets.InspectorAction{text: "Back"}
                                                map_direction := mod.widgets.InspectorAction{text: "All directions"}
                                                map_relation := mod.widgets.FilterInput{width: 220 height: 30 empty_text: "Filter relationship"}
                                            }
                                            fit_graph := mod.widgets.InspectorAction{text: "Fit"}
                                            trace_graph := mod.widgets.InspectorAction{text: "Trace"}
                                            Label{
                                                width: Fit height: Fit
                                                text: "Drag to pan · Scroll to zoom · Double-click to trace"
                                                draw_text.color: theme.color_text_meta
                                                draw_text.text_style: theme.font_body_s
                                            }
                                        }
                                        graph_counts := Label{
                                            width: Fill height: Fit
                                            max_lines: 2
                                            text_overflow: Ellipsis
                                            text: ""
                                            draw_text.color: theme.color_text_meta
                                            draw_text.text_style: theme.font_body_s
                                        }
                                        analysis_strip := RoundedView{
                                            width: Fill height: Fit
                                            flow: Down spacing: 6
                                            padding: Inset{left: 10 right: 10 top: 6 bottom: 6}
                                            draw_bg.color: #12263a
                                            draw_bg.border_radius: 9
                                            View{
                                                width: Fill height: Fit
                                                flow: Flow.Right{wrap: true} spacing: 6
                                                align: Align{y: 0.5}
                                                Label{text: "Path" draw_text.color: #eef4ff draw_text.text_style: theme.font_bold}
                                                path_start := mod.widgets.InspectorAction{text: "Set start"}
                                                path_target := mod.widgets.InspectorAction{text: "Set target"}
                                                path_run := mod.widgets.InspectorAction{text: "Find path"}
                                                path_clear := mod.widgets.InspectorAction{text: "Clear"}
                                                path_copy := mod.widgets.InspectorAction{text: "Copy path"}
                                                View{width: 12 height: 1}
                                                Label{text: "Impact" draw_text.color: #e1f6f2 draw_text.text_style: theme.font_bold}
                                                impact_run := mod.widgets.InspectorAction{text: "Trace incoming"}
                                                impact_copy := mod.widgets.InspectorAction{text: "Copy evidence"}
                                                impact_clear := mod.widgets.InspectorAction{text: "Clear"}
                                            }
                                            path_controls := View{
                                                width: Fill height: Fit visible: false
                                                flow: Down spacing: 4
                                                View{width: Fill height: Fit flow: Right spacing: 10
                                                    path_from_label := Label{width: Fill height: Fit max_lines: 1 text: "Start · not set" text_overflow: Ellipsis draw_text.color: #9acaff}
                                                    path_to_label := Label{width: Fill height: Fit max_lines: 1 text: "Target · not set" text_overflow: Ellipsis draw_text.color: #9acaff}
                                                }
                                                path_status := Label{width: Fill height: Fit max_lines: 2 text_overflow: Ellipsis text: "" draw_text.color: #a4b7cc}
                                                path_chain := Label{
                                                    width: Fill height: Fit visible: false
                                                    max_lines: 2
                                                    text_overflow: Ellipsis text: ""
                                                    draw_text.color: #a4e3dc
                                                    draw_text.text_style: theme.font_code
                                                }
                                            }
                                            impact_controls := View{
                                                width: Fill height: Fit visible: false
                                                impact_status := Label{
                                                    width: Fill height: Fit max_lines: 2 text_overflow: Ellipsis
                                                    text: "" draw_text.color: #a4e3dc
                                                    draw_text.text_style: theme.font_body_s
                                                }
                                            }
                                        }
                                    }
                                    View{
                                        width: Fill height: Fill new_batch: true
                                        dag := mod.widgets.DagView{width: Fill height: Fill}
                                    }
                                }
                            }

                            estate_pane := View{
                                width: Fill height: Fill
                                visible: false
                                padding: Inset{left: theme.space_6, right: theme.space_6, top: theme.space_1, bottom: theme.space_6}
                                View{
                                    width: Fill height: Fill new_batch: true
                                    estate_canvas := mod.widgets.EstateMap{width: Fill height: Fill}
                                }
                            }
                        }


                        inspector_rail := SolidView{
                            width: 240 height: Fill
                            flow: Down spacing: theme.space_2
                            padding: Inset{left: theme.space_4, right: theme.space_4, top: theme.space_5, bottom: theme.space_4}
                            draw_bg.color: #0b1d2b

                            View{
                                width: Fill height: Fit flow: Right spacing: 4 align: Align{y: 0.5}
                                SectionLabel{text: "RESOURCE"}
                                Filler{}
                                inspect_configuration := mod.widgets.InspectorAction{text: "Investigate"}
                            }
                            SolidView{width: Fill height: 1 draw_bg.color: theme.color_u_1}
                            ScrollYView{
                                width: Fill height: Fill
                                flow: Down spacing: theme.space_2
                                detail_body := mod.widgets.DetailFields{}
                                View{
                                    width: Fill height: Fit flow: Right spacing: 8 align: Align{y: 0.5}
                                    SectionLabel{text: "TAGS"}
                                    Filler{}
                                    detail_all_tags := mod.widgets.InspectorAction{text: "Show all tags"}
                                }
                                detail_tags := Label{
                                    width: Fill height: Fit
                                    text: ""
                                    draw_text.color: theme.color_text
                                    draw_text.text_style: theme.font_body_s
                                }
                                detail_empty := Label{
                                    width: Fill height: Fit
                                    visible: false
                                    text: "Select a resource to inspect."
                                    draw_text.color: theme.color_text_meta
                                    draw_text.text_style: theme.font_body_s
                                }
                            }
                        }
                    }
                    }
                }
            }
        }
    }
}
