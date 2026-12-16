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


                    CachedView{width: Fill height: 68
                        SolidView{
                            width: Fill height: 68
                            flow: Right spacing: 16
                            align: Align{y: 0.5}
                            padding: Inset{left: 26 right: 26}
                            draw_bg.color: #101b2a
                            RoundedView{
                                width: 34 height: 34 align: Align{x: 0.5 y: 0.5}
                                draw_bg.color: #1e3b54
                                draw_bg.border_radius: 10
                                Label{text: "A" draw_text.color: #dff8f3 draw_text.text_style: theme.font_bold}
                            }
                            Label{
                                width: Fit height: Fit
                                text: "AWS Inventory"
                                draw_text.color: #eef5ff
                                draw_text.text_style: theme.font_bold{font_size: 15}
                            }
                            View{width: 1 height: 24 show_bg: true draw_bg.color: #263849}
                            View{
                                width: Fit height: Fit flow: Right spacing: 4
                                table_tab := WorkspaceTab{text: "Inventory"}
                                estate_tab := WorkspaceTab{text: "Estate"}
                                overview_tab := WorkspaceTab{text: "Overview"}
                            }
                            Filler{}
                            collection_status := ViewTab{text: "Collection status"}
                            summary := Label{visible: false text: ""}
                        }
                    }
                    scene_motion := SolidView{width: Fill height: 2 draw_bg.color: #233044}
                    palette := mod.widgets.CommandPalette{}

                    ops_workspace := View{
                        width: Fill height: Fill
                        visible: false
                        ops_panel := mod.widgets.OperationsPanel{}
                    }
                    overview_workspace := View{
                        width: Fill height: Fill
                        visible: false
                        overview_panel := mod.widgets.OverviewPanel{}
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

                    View{
                        width: Fill height: Fill
                        flow: Right spacing: 0


                        facet_rail := SolidView{
                            width: 192 height: Fill
                            flow: Down spacing: theme.space_1
                            padding: Inset{left: 20, right: 16, top: 18, bottom: 18}
                            draw_bg.color: #0c1c29
                            ScrollYView{
                            width: Fill height: Fill
                            flow: Down spacing: 2
                            View{
                                width: Fill height: 26 flow: Right spacing: 4 align: Align{y: 0.5}
                                View{width: 3 height: 18 all_mark := RailMark{}}
                                all_button := FilterChip{text: "All resources"}
                            }
                            View{width: Fill height: theme.space_2}
                            account_heading := SectionLabel{text: "ACCOUNTS"}
                            account_option_0_row := View{
                                width: Fill height: 26 flow: Right spacing: 4 align: Align{y: 0.5}
                                View{width: 3 height: 18 prod_mark := RailMark{}}
                                prod_button := FilterChip{text: "prod"}
                            }
                            account_option_1_row := View{
                                width: Fill height: 26 flow: Right spacing: 4 align: Align{y: 0.5}
                                View{width: 3 height: 18 staging_mark := RailMark{}}
                                staging_button := FilterChip{text: "staging"}
                            }
                            account_option_2_row := View{
                                width: Fill height: 26 flow: Right spacing: 4 align: Align{y: 0.5}
                                View{width: 3 height: 18 sandbox_mark := RailMark{}}
                                sandbox_button := FilterChip{text: "sandbox"}
                            }

                            View{width: Fill height: theme.space_2}
                            region_heading := SectionLabel{text: "REGIONS"}
                            region_option_0_row := View{
                                width: Fill height: 26 flow: Right spacing: 4 align: Align{y: 0.5}
                                View{width: 3 height: 18 useast_mark := RailMark{}}
                                useast_button := FilterChip{text: "us-east-1"}
                            }
                            region_option_1_row := View{
                                width: Fill height: 26 flow: Right spacing: 4 align: Align{y: 0.5}
                                View{width: 3 height: 18 euwest_mark := RailMark{}}
                                euwest_button := FilterChip{text: "eu-west-1"}
                            }

                            View{width: Fill height: theme.space_2}
                            kind_heading := SectionLabel{text: "KINDS"}
                            kind_option_0_row := View{
                                width: Fill height: 26 flow: Right spacing: 4 align: Align{y: 0.5}
                                View{width: 3 height: 18 ec2_mark := RailMark{}}
                                ec2_button := FilterChip{text: "ec2"}
                            }
                            kind_option_1_row := View{
                                width: Fill height: 26 flow: Right spacing: 4 align: Align{y: 0.5}
                                View{width: 3 height: 18 s3_mark := RailMark{}}
                                s3_button := FilterChip{text: "s3"}
                            }
                            kind_option_2_row := View{
                                width: Fill height: 26 flow: Right spacing: 4 align: Align{y: 0.5}
                                View{width: 3 height: 18 rds_mark := RailMark{}}
                                rds_button := FilterChip{text: "rds"}
                            }
                            kind_option_3_row := View{
                                width: Fill height: 26 flow: Right spacing: 4 align: Align{y: 0.5}
                                View{width: 3 height: 18 lambda_mark := RailMark{}}
                                lambda_button := FilterChip{text: "lambda"}
                            }
                            View{width: Fill height: theme.space_2}
                            changed_heading := SectionLabel{text: "CHANGED"}
                            // One row of four segments; the active one shows a teal underline.
                            View{width: Fill height: Fit flow: Right spacing: 3
                                View{width: Fill height: Fit flow: Down spacing: 1
                                    changed_any := FilterChip{width: Fill height: 24 align: Align{x: 0.5 y: 0.5} label_align: Align{x: 0.5 y: 0.5} padding: Inset{left: 2 right: 2 top: 0 bottom: 0} text: "Any"}
                                    changed_any_mark := mod.widgets.RailMark{width: Fill height: 2}
                                }
                                View{width: Fill height: Fit flow: Down spacing: 1
                                    changed_24h := FilterChip{width: Fill height: 24 align: Align{x: 0.5 y: 0.5} label_align: Align{x: 0.5 y: 0.5} padding: Inset{left: 2 right: 2 top: 0 bottom: 0} text: "24h"}
                                    changed_24h_mark := mod.widgets.RailMark{width: Fill height: 2}
                                }
                                View{width: Fill height: Fit flow: Down spacing: 1
                                    changed_7d := FilterChip{width: Fill height: 24 align: Align{x: 0.5 y: 0.5} label_align: Align{x: 0.5 y: 0.5} padding: Inset{left: 2 right: 2 top: 0 bottom: 0} text: "7d"}
                                    changed_7d_mark := mod.widgets.RailMark{width: Fill height: 2}
                                }
                                View{width: Fill height: Fit flow: Down spacing: 1
                                    changed_30d := FilterChip{width: Fill height: 24 align: Align{x: 0.5 y: 0.5} label_align: Align{x: 0.5 y: 0.5} padding: Inset{left: 2 right: 2 top: 0 bottom: 0} text: "30d"}
                                    changed_30d_mark := mod.widgets.RailMark{width: Fill height: 2}
                                }
                            }
                            View{width: Fill height: theme.space_2}
                            SectionLabel{text: "EXACT FILTERS"}
                            account_filter_input := mod.widgets.FilterInput{height: 28 empty_text: "Account ID"}
                            region_filter_input := mod.widgets.FilterInput{height: 28 empty_text: "Region"}
                            kind_filter_input := mod.widgets.FilterInput{height: 28 empty_text: "Resource kind"}
                            SectionLabel{text: "EXACT TAG FILTER"}
                            tag_key_input := mod.widgets.FilterInput{height: 28 empty_text: "Tag key"}
                            tag_value_input := mod.widgets.FilterInput{height: 28 empty_text: "Tag value · blank ok"}
                            tag_value_exact := mod.widgets.RailCheck{text: "Match value"}
                            // Clear space so the scroll area ends above Saved views.
                            View{width: Fill height: 8}
                            }
                            saved_views := mod.widgets.InspectorAction{text: "Saved views"}
                            motion_toggle := mod.widgets.RailCheck{text: "Reduce motion"}
                            key_hint := Label{
                                width: Fill height: Fit
                                text: "Alt ↑ / ↓ · Select resource"
                                draw_text.color: #91a9ba
                                draw_text.text_style: theme.font_body_s
                            }
                        }


                        SolidView{
                            width: Fill height: Fill
                            flow: Down spacing: 0
                            draw_bg.color: #071522

                            View{
                                width: Fill height: 60
                                flow: Right spacing: theme.space_2
                                padding: Inset{left: 28, right: 24, top: theme.space_3, bottom: theme.space_2}
                                align: Align{y: 0.5}
                                inventory_workspace_title := Label{
                                    height: Fit
                                    text: "Inventory"
                                    draw_text.color: #eff6fc
                                    draw_text.text_style: theme.font_title_s
                                }
                                table_status := Label{
                                    width: Fit height: Fit
                                    max_lines: 1
                                    text: ""
                                    draw_text.color: theme.color_text
                                    draw_text.text_style: theme.font_body_s
                                }
                                inventory_header_spacer := View{width: Fill height: 1}
                                estate_status := Label{
                                    width: Fill height: Fit
                                    visible: false
                                    max_lines: 1
                                    text_overflow: Ellipsis
                                    text: ""
                                    draw_text.color: theme.color_text_meta
                                    draw_text.text_style: theme.font_body_s
                                }
                                estate_open := mod.widgets.InspectorAction{visible: false text: "View relationships"}
                                estate_fit := mod.widgets.InspectorAction{visible: false text: "Fit"}
                                details_toggle := ViewTab{visible: false text: "Details"}
                                export_csv := ViewTab{visible: false text: "Export CSV"}
                                refresh_button := ViewTab{text: "Refresh"}
                                sql_toggle := ViewTab{text: "SQL"}
                                search_input := mod.widgets.FilterInput{width: 220 height: 30 empty_text: "Find name or ID · Ctrl K"}
                            }

                            sql_panel := View{
                                width: Fill height: Fill
                                visible: false
                                flow: Down spacing: 10
                                padding: Inset{left: 24 right: 24 top: 20 bottom: 20}
                                Label{
                                    width: Fill height: Fit
                                    text: "Read-only SQL · reader access is checked before each bounded query"
                                    draw_text.color: #b8c9d6
                                    draw_text.text_style: theme.font_body_s
                                }
                                sql_input := mod.widgets.FilterInput{
                                    width: Fill height: 36
                                    empty_text: "Try SELECT 42 AS answer"
                                }
                                View{width: Fill height: Fit flow: Right spacing: 12 align: Align{y: 0.5}
                                    sql_run := ViewTab{text: "Run query"}
                                    sql_status := Label{width: Fill height: Fit max_lines: 2 text: "Queries use a read-only PostgreSQL role and bounded results." draw_text.color: #91a9ba}
                                }
                                sql_results := Label{
                                    width: Fill height: Fill
                                    max_lines: 30
                                    text_overflow: Ellipsis
                                    text: ""
                                    draw_text.color: #d1deea
                                    draw_text.text_style: theme.font_code
                                }
                            }

                            table_pane := View{
                                width: Fill height: Fill
                                flow: Down spacing: 0

                            SolidView{
                                width: Fill height: 38
                                flow: Right spacing: 0
                                padding: Inset{left: theme.space_6, right: theme.space_6, top: 0 bottom: 0}
                                align: Align{y: 0.5}
                                draw_bg.color: #0e2332
                                // Same cell structure as the table rows (sized View around a
                                // Fill-width label) so header text and row text share columns.
                                View{width: Fill height: Fit padding: Inset{right: 16}
                                    sort_name := mod.widgets.ColumnSort{width: Fill text: "NAME"}
                                }
                                View{width: Fill height: Fit padding: Inset{right: 16}
                                    sort_id := mod.widgets.ColumnSort{width: Fill text: "ID"}
                                }
                                View{width: mod.widgets.cmdb_col_kind height: Fit padding: Inset{right: 16}
                                    sort_kind := mod.widgets.ColumnSort{width: Fill text: "KIND"}
                                }
                                View{width: mod.widgets.cmdb_col_region height: Fit
                                    sort_region := mod.widgets.ColumnSort{width: Fill text: "REGION"}
                                }
                                account_head := View{width: mod.widgets.cmdb_col_account height: Fit
                                    sort_account := mod.widgets.ColumnSort{width: Fill text: "ACCOUNT"}
                                }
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
                                            map_focus := mod.widgets.InspectorAction{text: "Map focus"}
                                            map_gesture_hint := Label{
                                                width: Fit height: Fit
                                                text: "Drag to pan · Scroll to zoom · Double-click to focus"
                                                draw_text.color: #a4b7cc
                                                draw_text.text_style: theme.font_body_s
                                            }
                                        }
                                        graph_counts := Label{
                                            width: Fill height: Fit
                                            max_lines: 2
                                            text_overflow: Ellipsis
                                            text: ""
                                            draw_text.color: #b8c9d6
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
                            width: 260 height: Fill
                            flow: Down spacing: theme.space_2
                            padding: Inset{left: 22, right: 22, top: 26, bottom: 18}
                            draw_bg.color: #0c1c29

                            View{
                                width: Fill height: Fit flow: Right spacing: 4 align: Align{y: 0.5}
                                SectionLabel{text: "RESOURCE"}
                                Filler{}
                                inspect_configuration := mod.widgets.InspectorAction{text: "Configuration"}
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
