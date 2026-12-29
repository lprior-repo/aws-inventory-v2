use makepad_widgets::*;

use crate::app::App;

script_mod! {
    use mod.prelude.widgets.*
    use mod.widgets.*

    let OntologyChip = ViewTab{
        width: Fill height: Fit
        align: Align{x: 0.0 y: 0.5}
        label_align: Align{x: 0.0 y: 0.5}
        text: ""
        draw_bg +: {
            border_size: 0.0
            color: mod.tokens.surface, color_hover: mod.tokens.surface_raised
            color_focus: mod.tokens.surface, color_down: mod.tokens.surface_hover
            border_color_hover: mod.tokens.border_strong, border_color_focus: mod.tokens.border
        }
        draw_text +: {
            color: mod.tokens.text_secondary, color_hover: mod.tokens.text_strong
            color_focus: mod.tokens.text, color_down: mod.tokens.text_strong
            text_style: theme.font_body_s
            max_lines: 1
            text_overflow: Ellipsis
        }
    }

    let OntologyEndpoint = OntologyChip{
        height: Fit
        visible: false
        padding: Inset{left: 8 right: 8 top: 5 bottom: 5}
        draw_bg +: {
            color: mod.tokens.surface_raised
            color_hover: mod.tokens.surface_hover
            color_down: mod.tokens.surface_selected
            border_size: 0.0
        }
        draw_text +: {max_lines: 2 color: mod.tokens.text}
    }

    let WorkspaceTab = ViewTab{
        height: 28
        padding: Inset{left: 12 right: 12 top: 0 bottom: 0}
        draw_bg +: {
            color: mod.tokens.transparent
            color_hover: mod.tokens.surface_hover
            color_down: mod.tokens.surface_selected
            border_color: mod.tokens.transparent
            border_radius: 7
        }
        draw_text.color: mod.tokens.text_muted
    }

    startup() do #(App::script_component(vm)){
        ui: Root{
            main_window := Window{
                window.title: "AWS Inventory"
                window.inner_size: vec2(1440, 900)
                pass.clear_color: mod.tokens.bg
                body +: {
                    width: Fill height: Fill
                    flow: Down spacing: 0
                    padding: 0
                    margin: 0

                    CachedView{width: Fill height: 68
                        AppBar{
                            width: Fill height: 68 bar_height: 68
                            padding: Inset{left: 26 right: 26 top: 0 bottom: 0}
                            gap: 16
                            draw_bg +: {
                                color: mod.tokens.surface
                                color_raised: mod.tokens.surface
                            }
                            leading: View{
                                width: Fit height: Fit
                                flow: Right spacing: 16
                                align: Align{y: 0.5}
                                RoundedView{
                                    width: 34 height: 34 align: Align{x: 0.5 y: 0.5}
                                    draw_bg.color: mod.tokens.surface_hover
                                    draw_bg.border_radius: 10
                                    Label{text: "A" draw_text.color: mod.tokens.text draw_text.text_style: theme.font_bold}
                                }
                                Label{
                                    width: Fit height: Fit
                                    text: "AWS Inventory"
                                    draw_text.color: mod.tokens.text
                                    draw_text.text_style: theme.font_bold{font_size: 15}
                                }
                                View{width: 1 height: 24 show_bg: true draw_bg.color: mod.tokens.surface_hover}
                            }
                            center: RoundedView{
                                width: Fit height: Fit flow: Right spacing: 2
                                align: Align{y: 0.5}
                                padding: Inset{left: 3 right: 3 top: 3 bottom: 3}
                                draw_bg.color: mod.tokens.surface
                                draw_bg.border_color: mod.tokens.border
                                draw_bg.border_size: 1.0
                                draw_bg.border_radius: 10
                                table_tab := WorkspaceTab{text: "Inventory"}
                                estate_tab := WorkspaceTab{text: "Estate"}
                                overview_tab := WorkspaceTab{text: "Overview"}
                                ontology_tab := WorkspaceTab{text: "Ontology"}
                            }
                            trailing: View{
                                width: Fit height: Fit flow: Right spacing: 4
                                align: Align{y: 0.5}
                                command_search := ViewTab{text: "Commands"}
                                collection_status := ViewTab{text: "Collection status"}
                                summary := Label{visible: false text: ""}
                            }
                        }
                    }
                    scene_motion := SolidView{width: Fill height: 2 draw_bg.color: mod.tokens.surface_hover}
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
                    ontology_workspace := View{
                        width: Fill height: Fill
                        visible: false
                        flow: Down spacing: 0
                        ontology_toolbar := View{
                            width: Fill height: Fit flow: Right spacing: 8
                            align: Align{y: 0.5}
                            padding: Inset{left: theme.space_6, right: theme.space_6, top: theme.space_2, bottom: theme.space_2}
                            ontology_status := Label{
                                width: Fill height: Fit
                                text_overflow: Ellipsis
                                draw_text.color: mod.tokens.text_secondary
                                draw_text.text_style: theme.font_body_s
                            }
                            ontology_find_count := Label{
                                width: Fit height: Fit visible: false
                                draw_text.color: mod.tokens.text_muted
                                draw_text.text_style: theme.font_body_s
                            }
                            ontology_tag_search := mod.widgets.FilterInput{width: 210 height: 28 visible: false empty_text: "Filter tag key or value"}
                            ontology_lens := ViewTab{text: "All kinds" visible: false}
                            ontology_roles := ViewTab{text: "IAM roles" visible: false}
                            ontology_tags := ViewTab{text: "Shared tags"}
                            ontology_find := mod.widgets.FilterInput{width: 200 height: 30 empty_text: "Find kind · Enter cycles"}
                            ontology_fit := ViewTab{text: "Fit"}
                        }
                        ontology_body := View{
                            width: Fill height: Fill flow: Right spacing: 0
                            View{
                                width: Fill height: Fill new_batch: true
                                ontology_canvas := mod.widgets.DagView{width: Fill height: Fill}
                            }
                            ontology_panel := RoundedView{
                                width: 320 height: Fill flow: Down spacing: 0
                                padding: Inset{left: theme.space_3, right: theme.space_3, top: theme.space_3, bottom: theme.space_3}
                                draw_bg.color: mod.tokens.surface
                                draw_bg.border_color: mod.tokens.border
                                draw_bg.border_size: 1.0
                                ontology_scroll := ScrollYView{
                                    width: Fill height: Fill flow: Down spacing: theme.space_2
                                    ontology_kind_row := View{
                                        width: Fill height: Fit flow: Right spacing: 8 align: Align{y: 0.5}
                                        ontology_swatch := RoundedView{width: 12 height: 12 visible: false draw_bg.border_radius: 3.0 draw_bg.color: mod.tokens.surface_hover}
                                        ontology_kind_title := Label{
                                            width: Fill height: Fit
                                            text_overflow: Ellipsis
                                            draw_text.color: mod.tokens.text
                                            draw_text.text_style: theme.font_bold{font_size: 12}
                                        }
                                    }
                                    ontology_relation_title := Label{
                                        width: Fill height: Fit
                                        draw_text.color: mod.tokens.text_secondary
                                        draw_text.text_style: theme.font_body_s
                                    }
                                    View{
                                        width: Fill height: Fit flow: Flow.Right{wrap: true} spacing: 6
                                        ontology_back := ViewTab{visible: false text: "Back"}
                                        ontology_toggle_members := ViewTab{visible: false text: "Resources"}
                                        ontology_show_inventory := ViewTab{visible: false text: "Show in Inventory"}
                                        ontology_center_kind := ViewTab{visible: false text: "Focus here"}
                                    }
                                    ontology_types_pager := View{
                                        width: Fill height: Fit flow: Right spacing: 4 align: Align{y: 0.5} visible: false
                                        ontology_types_first := ViewTab{text: "«"}
                                        ontology_types_prev := ViewTab{text: "‹"}
                                        ontology_types_range := Label{width: Fill height: Fit draw_text.color: mod.tokens.text_secondary draw_text.text_style: theme.font_body_s}
                                        ontology_types_next := ViewTab{text: "›"}
                                        ontology_types_last := ViewTab{text: "»"}
                                    }
                                    ontology_top := View{
                                        width: Fill height: Fit flow: Down spacing: 6
                                        ontology_top_count_unit := Label{width: Fill height: Fit text: "RELATIONSHIPS" draw_text.color: mod.tokens.text_muted draw_text.text_style: theme.font_bold{font_size: theme.type_label_s_size}}
                                        ontology_top_row_0 := View{
                                            width: Fill height: Fit flow: Right spacing: 6 align: Align{y: 0.5} visible: false
                                            ontology_top_col_0 := View{width: Fill height: Fit flow: Down spacing: 2
                                                ontology_top_0 := ViewTab{width: Fill height: Fit align: Align{x: 0.0 y: 0.5} text: ""}
                                                ontology_top_pill_0 := RoundedView{width: Fill height: Fit padding: Inset{left: 0 right: 0 top: 0 bottom: 0} draw_bg.color: mod.tokens.surface draw_bg.border_radius: 4.0
                                                    ontology_top_name_0 := OntologyChip{}
                                                }
                                            }
                                            ontology_top_count_0 := Label{width: Fit height: Fit draw_text.color: mod.tokens.text_secondary draw_text.text_style: theme.font_body_s}
                                        }
                                        ontology_top_row_1 := View{
                                            width: Fill height: Fit flow: Right spacing: 6 align: Align{y: 0.5} visible: false
                                            ontology_top_col_1 := View{width: Fill height: Fit flow: Down spacing: 2
                                                ontology_top_1 := ViewTab{width: Fill height: Fit align: Align{x: 0.0 y: 0.5} text: ""}
                                                ontology_top_pill_1 := RoundedView{width: Fill height: Fit padding: Inset{left: 0 right: 0 top: 0 bottom: 0} draw_bg.color: mod.tokens.surface draw_bg.border_radius: 4.0
                                                    ontology_top_name_1 := OntologyChip{}
                                                }
                                            }
                                            ontology_top_count_1 := Label{width: Fit height: Fit draw_text.color: mod.tokens.text_secondary draw_text.text_style: theme.font_body_s}
                                        }
                                        ontology_top_row_2 := View{
                                            width: Fill height: Fit flow: Right spacing: 6 align: Align{y: 0.5} visible: false
                                            ontology_top_col_2 := View{width: Fill height: Fit flow: Down spacing: 2
                                                ontology_top_2 := ViewTab{width: Fill height: Fit align: Align{x: 0.0 y: 0.5} text: ""}
                                                ontology_top_pill_2 := RoundedView{width: Fill height: Fit padding: Inset{left: 0 right: 0 top: 0 bottom: 0} draw_bg.color: mod.tokens.surface draw_bg.border_radius: 4.0
                                                    ontology_top_name_2 := OntologyChip{}
                                                }
                                            }
                                            ontology_top_count_2 := Label{width: Fit height: Fit draw_text.color: mod.tokens.text_secondary draw_text.text_style: theme.font_body_s}
                                        }
                                        ontology_top_row_3 := View{
                                            width: Fill height: Fit flow: Right spacing: 6 align: Align{y: 0.5} visible: false
                                            ontology_top_col_3 := View{width: Fill height: Fit flow: Down spacing: 2
                                                ontology_top_3 := ViewTab{width: Fill height: Fit align: Align{x: 0.0 y: 0.5} text: ""}
                                                ontology_top_pill_3 := RoundedView{width: Fill height: Fit padding: Inset{left: 0 right: 0 top: 0 bottom: 0} draw_bg.color: mod.tokens.surface draw_bg.border_radius: 4.0
                                                    ontology_top_name_3 := OntologyChip{}
                                                }
                                            }
                                            ontology_top_count_3 := Label{width: Fit height: Fit draw_text.color: mod.tokens.text_secondary draw_text.text_style: theme.font_body_s}
                                        }
                                        ontology_top_row_4 := View{
                                            width: Fill height: Fit flow: Right spacing: 6 align: Align{y: 0.5} visible: false
                                            ontology_top_col_4 := View{width: Fill height: Fit flow: Down spacing: 2
                                                ontology_top_4 := ViewTab{width: Fill height: Fit align: Align{x: 0.0 y: 0.5} text: ""}
                                                ontology_top_pill_4 := RoundedView{width: Fill height: Fit padding: Inset{left: 0 right: 0 top: 0 bottom: 0} draw_bg.color: mod.tokens.surface draw_bg.border_radius: 4.0
                                                    ontology_top_name_4 := OntologyChip{}
                                                }
                                            }
                                            ontology_top_count_4 := Label{width: Fit height: Fit draw_text.color: mod.tokens.text_secondary draw_text.text_style: theme.font_body_s}
                                        }
                                        ontology_top_row_5 := View{
                                            width: Fill height: Fit flow: Right spacing: 6 align: Align{y: 0.5} visible: false
                                            ontology_top_col_5 := View{width: Fill height: Fit flow: Down spacing: 2
                                                ontology_top_5 := ViewTab{width: Fill height: Fit align: Align{x: 0.0 y: 0.5} text: ""}
                                                ontology_top_pill_5 := RoundedView{width: Fill height: Fit padding: Inset{left: 0 right: 0 top: 0 bottom: 0} draw_bg.color: mod.tokens.surface draw_bg.border_radius: 4.0
                                                    ontology_top_name_5 := OntologyChip{}
                                                }
                                            }
                                            ontology_top_count_5 := Label{width: Fit height: Fit draw_text.color: mod.tokens.text_secondary draw_text.text_style: theme.font_body_s}
                                        }
                                        ontology_top_row_6 := View{
                                            width: Fill height: Fit flow: Right spacing: 6 align: Align{y: 0.5} visible: false
                                            ontology_top_col_6 := View{width: Fill height: Fit flow: Down spacing: 2
                                                ontology_top_6 := ViewTab{width: Fill height: Fit align: Align{x: 0.0 y: 0.5} text: ""}
                                                ontology_top_pill_6 := RoundedView{width: Fill height: Fit padding: Inset{left: 0 right: 0 top: 0 bottom: 0} draw_bg.color: mod.tokens.surface draw_bg.border_radius: 4.0
                                                    ontology_top_name_6 := OntologyChip{}
                                                }
                                            }
                                            ontology_top_count_6 := Label{width: Fit height: Fit draw_text.color: mod.tokens.text_secondary draw_text.text_style: theme.font_body_s}
                                        }
                                        ontology_top_row_7 := View{
                                            width: Fill height: Fit flow: Right spacing: 6 align: Align{y: 0.5} visible: false
                                            ontology_top_col_7 := View{width: Fill height: Fit flow: Down spacing: 2
                                                ontology_top_7 := ViewTab{width: Fill height: Fit align: Align{x: 0.0 y: 0.5} text: ""}
                                                ontology_top_pill_7 := RoundedView{width: Fill height: Fit padding: Inset{left: 0 right: 0 top: 0 bottom: 0} draw_bg.color: mod.tokens.surface draw_bg.border_radius: 4.0
                                                    ontology_top_name_7 := OntologyChip{}
                                                }
                                            }
                                            ontology_top_count_7 := Label{width: Fit height: Fit draw_text.color: mod.tokens.text_secondary draw_text.text_style: theme.font_body_s}
                                        }
                                        ontology_top_row_8 := View{
                                            width: Fill height: Fit flow: Right spacing: 6 align: Align{y: 0.5} visible: false
                                            ontology_top_col_8 := View{width: Fill height: Fit flow: Down spacing: 2
                                                ontology_top_8 := ViewTab{width: Fill height: Fit align: Align{x: 0.0 y: 0.5} text: ""}
                                                ontology_top_pill_8 := RoundedView{width: Fill height: Fit padding: Inset{left: 0 right: 0 top: 0 bottom: 0} draw_bg.color: mod.tokens.surface draw_bg.border_radius: 4.0
                                                    ontology_top_name_8 := OntologyChip{}
                                                }
                                            }
                                            ontology_top_count_8 := Label{width: Fit height: Fit draw_text.color: mod.tokens.text_secondary draw_text.text_style: theme.font_body_s}
                                        }
                                        ontology_top_row_9 := View{
                                            width: Fill height: Fit flow: Right spacing: 6 align: Align{y: 0.5} visible: false
                                            ontology_top_col_9 := View{width: Fill height: Fit flow: Down spacing: 2
                                                ontology_top_9 := ViewTab{width: Fill height: Fit align: Align{x: 0.0 y: 0.5} text: ""}
                                                ontology_top_pill_9 := RoundedView{width: Fill height: Fit padding: Inset{left: 0 right: 0 top: 0 bottom: 0} draw_bg.color: mod.tokens.surface draw_bg.border_radius: 4.0
                                                    ontology_top_name_9 := OntologyChip{}
                                                }
                                            }
                                            ontology_top_count_9 := Label{width: Fit height: Fit draw_text.color: mod.tokens.text_secondary draw_text.text_style: theme.font_body_s}
                                        }
                                        ontology_top_row_10 := View{
                                            width: Fill height: Fit flow: Right spacing: 6 align: Align{y: 0.5} visible: false
                                            ontology_top_col_10 := View{width: Fill height: Fit flow: Down spacing: 2
                                                ontology_top_10 := ViewTab{width: Fill height: Fit align: Align{x: 0.0 y: 0.5} text: ""}
                                                ontology_top_pill_10 := RoundedView{width: Fill height: Fit padding: Inset{left: 0 right: 0 top: 0 bottom: 0} draw_bg.color: mod.tokens.surface draw_bg.border_radius: 4.0
                                                    ontology_top_name_10 := OntologyChip{}
                                                }
                                            }
                                            ontology_top_count_10 := Label{width: Fit height: Fit draw_text.color: mod.tokens.text_secondary draw_text.text_style: theme.font_body_s}
                                        }
                                        ontology_top_row_11 := View{
                                            width: Fill height: Fit flow: Right spacing: 6 align: Align{y: 0.5} visible: false
                                            ontology_top_col_11 := View{width: Fill height: Fit flow: Down spacing: 2
                                                ontology_top_11 := ViewTab{width: Fill height: Fit align: Align{x: 0.0 y: 0.5} text: ""}
                                                ontology_top_pill_11 := RoundedView{width: Fill height: Fit padding: Inset{left: 0 right: 0 top: 0 bottom: 0} draw_bg.color: mod.tokens.surface draw_bg.border_radius: 4.0
                                                    ontology_top_name_11 := OntologyChip{}
                                                }
                                            }
                                            ontology_top_count_11 := Label{width: Fit height: Fit draw_text.color: mod.tokens.text_secondary draw_text.text_style: theme.font_body_s}
                                        }
                                        ontology_top_note := Label{width: Fill height: Fit visible: false draw_text.color: mod.tokens.text_muted draw_text.text_style: theme.font_body_s}
                                    }
                                    ontology_relations := View{
                                        width: Fill height: Fit flow: Down spacing: 6 visible: false
                                        ontology_relation_count_unit := Label{width: Fill height: Fit text: "RELATIONSHIPS" draw_text.color: mod.tokens.text_muted draw_text.text_style: theme.font_bold{font_size: theme.type_label_s_size}}
                                        ontology_relation_row_0_box := View{
                                            width: Fill height: Fit flow: Right spacing: 6 align: Align{y: 0.5} visible: false
                                            ontology_relation_col_0 := View{width: Fill height: Fit flow: Down spacing: 2
                                                ontology_relation_row_0 := ViewTab{width: Fill height: Fit align: Align{x: 0.0 y: 0.5} text: ""}
                                                ontology_relation_pill_0 := RoundedView{width: Fill height: Fit padding: Inset{left: 0 right: 0 top: 0 bottom: 0} draw_bg.color: mod.tokens.surface draw_bg.border_radius: 4.0
                                                    ontology_relation_name_0 := OntologyChip{}
                                                }
                                            }
                                            ontology_relation_count_0 := Label{width: Fit height: Fit draw_text.color: mod.tokens.text_secondary draw_text.text_style: theme.font_body_s}
                                        }
                                        ontology_relation_row_1_box := View{
                                            width: Fill height: Fit flow: Right spacing: 6 align: Align{y: 0.5} visible: false
                                            ontology_relation_col_1 := View{width: Fill height: Fit flow: Down spacing: 2
                                                ontology_relation_row_1 := ViewTab{width: Fill height: Fit align: Align{x: 0.0 y: 0.5} text: ""}
                                                ontology_relation_pill_1 := RoundedView{width: Fill height: Fit padding: Inset{left: 0 right: 0 top: 0 bottom: 0} draw_bg.color: mod.tokens.surface draw_bg.border_radius: 4.0
                                                    ontology_relation_name_1 := OntologyChip{}
                                                }
                                            }
                                            ontology_relation_count_1 := Label{width: Fit height: Fit draw_text.color: mod.tokens.text_secondary draw_text.text_style: theme.font_body_s}
                                        }
                                        ontology_relation_row_2_box := View{
                                            width: Fill height: Fit flow: Right spacing: 6 align: Align{y: 0.5} visible: false
                                            ontology_relation_col_2 := View{width: Fill height: Fit flow: Down spacing: 2
                                                ontology_relation_row_2 := ViewTab{width: Fill height: Fit align: Align{x: 0.0 y: 0.5} text: ""}
                                                ontology_relation_pill_2 := RoundedView{width: Fill height: Fit padding: Inset{left: 0 right: 0 top: 0 bottom: 0} draw_bg.color: mod.tokens.surface draw_bg.border_radius: 4.0
                                                    ontology_relation_name_2 := OntologyChip{}
                                                }
                                            }
                                            ontology_relation_count_2 := Label{width: Fit height: Fit draw_text.color: mod.tokens.text_secondary draw_text.text_style: theme.font_body_s}
                                        }
                                        ontology_relation_row_3_box := View{
                                            width: Fill height: Fit flow: Right spacing: 6 align: Align{y: 0.5} visible: false
                                            ontology_relation_col_3 := View{width: Fill height: Fit flow: Down spacing: 2
                                                ontology_relation_row_3 := ViewTab{width: Fill height: Fit align: Align{x: 0.0 y: 0.5} text: ""}
                                                ontology_relation_pill_3 := RoundedView{width: Fill height: Fit padding: Inset{left: 0 right: 0 top: 0 bottom: 0} draw_bg.color: mod.tokens.surface draw_bg.border_radius: 4.0
                                                    ontology_relation_name_3 := OntologyChip{}
                                                }
                                            }
                                            ontology_relation_count_3 := Label{width: Fit height: Fit draw_text.color: mod.tokens.text_secondary draw_text.text_style: theme.font_body_s}
                                        }
                                        ontology_relation_row_4_box := View{
                                            width: Fill height: Fit flow: Right spacing: 6 align: Align{y: 0.5} visible: false
                                            ontology_relation_col_4 := View{width: Fill height: Fit flow: Down spacing: 2
                                                ontology_relation_row_4 := ViewTab{width: Fill height: Fit align: Align{x: 0.0 y: 0.5} text: ""}
                                                ontology_relation_pill_4 := RoundedView{width: Fill height: Fit padding: Inset{left: 0 right: 0 top: 0 bottom: 0} draw_bg.color: mod.tokens.surface draw_bg.border_radius: 4.0
                                                    ontology_relation_name_4 := OntologyChip{}
                                                }
                                            }
                                            ontology_relation_count_4 := Label{width: Fit height: Fit draw_text.color: mod.tokens.text_secondary draw_text.text_style: theme.font_body_s}
                                        }
                                        ontology_relation_row_5_box := View{
                                            width: Fill height: Fit flow: Right spacing: 6 align: Align{y: 0.5} visible: false
                                            ontology_relation_col_5 := View{width: Fill height: Fit flow: Down spacing: 2
                                                ontology_relation_row_5 := ViewTab{width: Fill height: Fit align: Align{x: 0.0 y: 0.5} text: ""}
                                                ontology_relation_pill_5 := RoundedView{width: Fill height: Fit padding: Inset{left: 0 right: 0 top: 0 bottom: 0} draw_bg.color: mod.tokens.surface draw_bg.border_radius: 4.0
                                                    ontology_relation_name_5 := OntologyChip{}
                                                }
                                            }
                                            ontology_relation_count_5 := Label{width: Fit height: Fit draw_text.color: mod.tokens.text_secondary draw_text.text_style: theme.font_body_s}
                                        }
                                        ontology_relation_row_6_box := View{
                                            width: Fill height: Fit flow: Right spacing: 6 align: Align{y: 0.5} visible: false
                                            ontology_relation_col_6 := View{width: Fill height: Fit flow: Down spacing: 2
                                                ontology_relation_row_6 := ViewTab{width: Fill height: Fit align: Align{x: 0.0 y: 0.5} text: ""}
                                                ontology_relation_pill_6 := RoundedView{width: Fill height: Fit padding: Inset{left: 0 right: 0 top: 0 bottom: 0} draw_bg.color: mod.tokens.surface draw_bg.border_radius: 4.0
                                                    ontology_relation_name_6 := OntologyChip{}
                                                }
                                            }
                                            ontology_relation_count_6 := Label{width: Fit height: Fit draw_text.color: mod.tokens.text_secondary draw_text.text_style: theme.font_body_s}
                                        }
                                        ontology_relation_row_7_box := View{
                                            width: Fill height: Fit flow: Right spacing: 6 align: Align{y: 0.5} visible: false
                                            ontology_relation_col_7 := View{width: Fill height: Fit flow: Down spacing: 2
                                                ontology_relation_row_7 := ViewTab{width: Fill height: Fit align: Align{x: 0.0 y: 0.5} text: ""}
                                                ontology_relation_pill_7 := RoundedView{width: Fill height: Fit padding: Inset{left: 0 right: 0 top: 0 bottom: 0} draw_bg.color: mod.tokens.surface draw_bg.border_radius: 4.0
                                                    ontology_relation_name_7 := OntologyChip{}
                                                }
                                            }
                                            ontology_relation_count_7 := Label{width: Fit height: Fit draw_text.color: mod.tokens.text_secondary draw_text.text_style: theme.font_body_s}
                                        }
                                        ontology_relation_row_8_box := View{
                                            width: Fill height: Fit flow: Right spacing: 6 align: Align{y: 0.5} visible: false
                                            ontology_relation_col_8 := View{width: Fill height: Fit flow: Down spacing: 2
                                                ontology_relation_row_8 := ViewTab{width: Fill height: Fit align: Align{x: 0.0 y: 0.5} text: ""}
                                                ontology_relation_pill_8 := RoundedView{width: Fill height: Fit padding: Inset{left: 0 right: 0 top: 0 bottom: 0} draw_bg.color: mod.tokens.surface draw_bg.border_radius: 4.0
                                                    ontology_relation_name_8 := OntologyChip{}
                                                }
                                            }
                                            ontology_relation_count_8 := Label{width: Fit height: Fit draw_text.color: mod.tokens.text_secondary draw_text.text_style: theme.font_body_s}
                                        }
                                        ontology_relation_row_9_box := View{
                                            width: Fill height: Fit flow: Right spacing: 6 align: Align{y: 0.5} visible: false
                                            ontology_relation_col_9 := View{width: Fill height: Fit flow: Down spacing: 2
                                                ontology_relation_row_9 := ViewTab{width: Fill height: Fit align: Align{x: 0.0 y: 0.5} text: ""}
                                                ontology_relation_pill_9 := RoundedView{width: Fill height: Fit padding: Inset{left: 0 right: 0 top: 0 bottom: 0} draw_bg.color: mod.tokens.surface draw_bg.border_radius: 4.0
                                                    ontology_relation_name_9 := OntologyChip{}
                                                }
                                            }
                                            ontology_relation_count_9 := Label{width: Fit height: Fit draw_text.color: mod.tokens.text_secondary draw_text.text_style: theme.font_body_s}
                                        }
                                        ontology_relation_row_10_box := View{
                                            width: Fill height: Fit flow: Right spacing: 6 align: Align{y: 0.5} visible: false
                                            ontology_relation_col_10 := View{width: Fill height: Fit flow: Down spacing: 2
                                                ontology_relation_row_10 := ViewTab{width: Fill height: Fit align: Align{x: 0.0 y: 0.5} text: ""}
                                                ontology_relation_pill_10 := RoundedView{width: Fill height: Fit padding: Inset{left: 0 right: 0 top: 0 bottom: 0} draw_bg.color: mod.tokens.surface draw_bg.border_radius: 4.0
                                                    ontology_relation_name_10 := OntologyChip{}
                                                }
                                            }
                                            ontology_relation_count_10 := Label{width: Fit height: Fit draw_text.color: mod.tokens.text_secondary draw_text.text_style: theme.font_body_s}
                                        }
                                        ontology_relation_row_11_box := View{
                                            width: Fill height: Fit flow: Right spacing: 6 align: Align{y: 0.5} visible: false
                                            ontology_relation_col_11 := View{width: Fill height: Fit flow: Down spacing: 2
                                                ontology_relation_row_11 := ViewTab{width: Fill height: Fit align: Align{x: 0.0 y: 0.5} text: ""}
                                                ontology_relation_pill_11 := RoundedView{width: Fill height: Fit padding: Inset{left: 0 right: 0 top: 0 bottom: 0} draw_bg.color: mod.tokens.surface draw_bg.border_radius: 4.0
                                                    ontology_relation_name_11 := OntologyChip{}
                                                }
                                            }
                                            ontology_relation_count_11 := Label{width: Fit height: Fit draw_text.color: mod.tokens.text_secondary draw_text.text_style: theme.font_body_s}
                                        }
                                        ontology_relations_note := Label{width: Fill height: Fit visible: false draw_text.color: mod.tokens.text_muted draw_text.text_style: theme.font_body_s}
                                    }
                                    ontology_rows := View{
                                        width: Fill height: Fit flow: Down spacing: theme.space_1
                                        ontology_member_search := mod.widgets.FilterInput{
                                            width: Fill height: 28 visible: false empty_text: "Find name or ID in this list"
                                        }
                                        ontology_members_pager := View{
                                            width: Fill height: Fit flow: Right spacing: 4 align: Align{y: 0.5} visible: false
                                            ontology_members_first := ViewTab{text: "«"}
                                            ontology_members_prev := ViewTab{text: "‹"}
                                            ontology_members_range := Label{width: Fill height: Fit draw_text.color: mod.tokens.text_secondary draw_text.text_style: theme.font_body_s}
                                            ontology_members_next := ViewTab{text: "›"}
                                            ontology_members_last := ViewTab{text: "»"}
                                        }
                                        ontology_list_note := Label{width: Fill height: Fit visible: false draw_text.color: mod.tokens.text_muted draw_text.text_style: theme.font_body_s}
                                        ontology_row_0 := View{
                                            width: Fill height: Fit flow: Down spacing: 2 visible: false
                                            ontology_text_0 := Label{width: Fill height: Fit visible: false text_overflow: Ellipsis draw_text.color: mod.tokens.text draw_text.text_style: theme.font_body_s}
                                            ontology_explore_0 := OntologyEndpoint{}
                                            ontology_destination_0 := OntologyEndpoint{draw_text.color: mod.tokens.selection}
                                        }
                                        ontology_row_1 := View{
                                            width: Fill height: Fit flow: Down spacing: 2 visible: false
                                            ontology_text_1 := Label{width: Fill height: Fit visible: false text_overflow: Ellipsis draw_text.color: mod.tokens.text draw_text.text_style: theme.font_body_s}
                                            ontology_explore_1 := OntologyEndpoint{}
                                            ontology_destination_1 := OntologyEndpoint{draw_text.color: mod.tokens.selection}
                                        }
                                        ontology_row_2 := View{
                                            width: Fill height: Fit flow: Down spacing: 2 visible: false
                                            ontology_text_2 := Label{width: Fill height: Fit visible: false text_overflow: Ellipsis draw_text.color: mod.tokens.text draw_text.text_style: theme.font_body_s}
                                            ontology_explore_2 := OntologyEndpoint{}
                                            ontology_destination_2 := OntologyEndpoint{draw_text.color: mod.tokens.selection}
                                        }
                                        ontology_row_3 := View{
                                            width: Fill height: Fit flow: Down spacing: 2 visible: false
                                            ontology_text_3 := Label{width: Fill height: Fit visible: false text_overflow: Ellipsis draw_text.color: mod.tokens.text draw_text.text_style: theme.font_body_s}
                                            ontology_explore_3 := OntologyEndpoint{}
                                            ontology_destination_3 := OntologyEndpoint{draw_text.color: mod.tokens.selection}
                                        }
                                        ontology_row_4 := View{
                                            width: Fill height: Fit flow: Down spacing: 2 visible: false
                                            ontology_text_4 := Label{width: Fill height: Fit visible: false text_overflow: Ellipsis draw_text.color: mod.tokens.text draw_text.text_style: theme.font_body_s}
                                            ontology_explore_4 := OntologyEndpoint{}
                                            ontology_destination_4 := OntologyEndpoint{draw_text.color: mod.tokens.selection}
                                        }
                                        ontology_row_5 := View{
                                            width: Fill height: Fit flow: Down spacing: 2 visible: false
                                            ontology_text_5 := Label{width: Fill height: Fit visible: false text_overflow: Ellipsis draw_text.color: mod.tokens.text draw_text.text_style: theme.font_body_s}
                                            ontology_explore_5 := OntologyEndpoint{}
                                            ontology_destination_5 := OntologyEndpoint{draw_text.color: mod.tokens.selection}
                                        }
                                        ontology_row_6 := View{
                                            width: Fill height: Fit flow: Down spacing: 2 visible: false
                                            ontology_text_6 := Label{width: Fill height: Fit visible: false text_overflow: Ellipsis draw_text.color: mod.tokens.text draw_text.text_style: theme.font_body_s}
                                            ontology_explore_6 := OntologyEndpoint{}
                                            ontology_destination_6 := OntologyEndpoint{draw_text.color: mod.tokens.selection}
                                        }
                                        ontology_row_7 := View{
                                            width: Fill height: Fit flow: Down spacing: 2 visible: false
                                            ontology_text_7 := Label{width: Fill height: Fit visible: false text_overflow: Ellipsis draw_text.color: mod.tokens.text draw_text.text_style: theme.font_body_s}
                                            ontology_explore_7 := OntologyEndpoint{}
                                            ontology_destination_7 := OntologyEndpoint{draw_text.color: mod.tokens.selection}
                                        }
                                        ontology_row_8 := View{
                                            width: Fill height: Fit flow: Down spacing: 2 visible: false
                                            ontology_text_8 := Label{width: Fill height: Fit visible: false text_overflow: Ellipsis draw_text.color: mod.tokens.text draw_text.text_style: theme.font_body_s}
                                            ontology_explore_8 := OntologyEndpoint{}
                                            ontology_destination_8 := OntologyEndpoint{draw_text.color: mod.tokens.selection}
                                        }
                                        ontology_row_9 := View{
                                            width: Fill height: Fit flow: Down spacing: 2 visible: false
                                            ontology_text_9 := Label{width: Fill height: Fit visible: false text_overflow: Ellipsis draw_text.color: mod.tokens.text draw_text.text_style: theme.font_body_s}
                                            ontology_explore_9 := OntologyEndpoint{}
                                            ontology_destination_9 := OntologyEndpoint{draw_text.color: mod.tokens.selection}
                                        }
                                    }
                                    ontology_note := Label{width: Fill height: Fit visible: false draw_text.color: mod.tokens.warning draw_text.text_style: theme.font_body_s}
                                }
                            }
                        }
                    }
                    inventory_workspace := View{
                        width: Fill height: Fill
                        flow: Down spacing: 0

                    View{
                        width: Fill height: Fill
                        flow: Right spacing: 0

                        rail_split := mod.widgets.Sash{
                        width: Fill height: Fill
                        align: FromA(222.)
                        exact_floors: true
                        bar_reopens: false
                        size: 6.0
                        min_vertical: 150.
                        max_vertical: 540.
                        draw_bg +: {
                            color: mod.tokens.surface_hover
                            color_hover: mod.tokens.surface_selected
                            color_drag: mod.tokens.accent
                            color_focus: mod.tokens.accent
                            color_bg: mod.tokens.bg
                        }
                        a: View{
                        width: Fill height: Fill
                        facet_rail := SolidView{
                            width: Fill height: Fill
                            flow: Down spacing: theme.space_1
                            padding: Inset{left: 20, right: 16, top: 18, bottom: 18}
                            draw_bg.color: mod.tokens.surface
                            ScrollYView{
                            width: Fill height: Fill
                            flow: Down spacing: 2
                            View{
                                width: Fill height: 26 flow: Right spacing: 4 align: Align{y: 0.5}
                                View{width: 3 height: 18 all_mark := RailMark{}}
                                all_button := FilterChip{text: "All resources"}
                            }
                            View{width: Fill height: theme.space_2}
                            SectionLabel{text: "RECORD CLASS"}
                            class_all_row := View{
                                width: Fill height: 26 flow: Right spacing: 4 align: Align{y: 0.5}
                                View{width: 3 height: 18 class_all_mark := RailMark{}}
                                class_all := FilterChip{text: "All records"}
                            }
                            View{
                                width: Fill height: 26 flow: Right spacing: 4 align: Align{y: 0.5}
                                View{width: 3 height: 18 class_deployed_mark := RailMark{}}
                                class_deployed := FilterChip{text: "Deployed"}
                            }
                            View{
                                width: Fill height: 26 flow: Right spacing: 4 align: Align{y: 0.5}
                                View{width: 3 height: 18 class_normal_mark := RailMark{}}
                                class_normal := FilterChip{text: "Hide benchmarks"}
                            }
                            class_excluded_row := View{
                                width: Fill height: 26 flow: Right spacing: 4 align: Align{y: 0.5}
                                View{width: 3 height: 18 class_excluded_mark := RailMark{}}
                                class_excluded := FilterChip{text: "Excluded"}
                            }
                            class_unknown_row := View{
                                width: Fill height: 26 flow: Right spacing: 4 align: Align{y: 0.5}
                                View{width: 3 height: 18 class_unknown_mark := RailMark{}}
                                class_unknown := FilterChip{text: "Unclassified"}
                            }
                            View{width: Fill height: Fit flow: Right align: Align{y: 0.5}
                                account_heading := SectionLabel{width: Fill text: "ACCOUNTS"}
                                account_browse := ViewTab{width: Fit height: 22 text: "See all" visible: false draw_text.color: mod.tokens.text_link}
                            }
                            account_option_0_row := View{
                                width: Fill height: 26 flow: Right spacing: 4 align: Align{y: 0.5} cursor: MouseCursor.Hand
                                View{width: 3 height: 18 prod_mark := RailMark{}}
                                prod_button := FilterChip{text: "prod"}
                            }
                            account_option_1_row := View{
                                width: Fill height: 26 flow: Right spacing: 4 align: Align{y: 0.5} cursor: MouseCursor.Hand
                                View{width: 3 height: 18 staging_mark := RailMark{}}
                                staging_button := FilterChip{text: "staging"}
                            }
                            account_option_2_row := View{
                                width: Fill height: 26 flow: Right spacing: 4 align: Align{y: 0.5} cursor: MouseCursor.Hand
                                View{width: 3 height: 18 sandbox_mark := RailMark{}}
                                sandbox_button := FilterChip{text: "sandbox"}
                            }

                            View{width: Fill height: theme.space_2}
                            View{width: Fill height: Fit flow: Right align: Align{y: 0.5}
                                region_heading := SectionLabel{width: Fill text: "REGIONS"}
                                region_browse := ViewTab{width: Fit height: 22 text: "See all" visible: false draw_text.color: mod.tokens.text_link}
                            }
                            region_option_0_row := View{
                                width: Fill height: 26 flow: Right spacing: 4 align: Align{y: 0.5} cursor: MouseCursor.Hand
                                View{width: 3 height: 18 useast_mark := RailMark{}}
                                useast_button := FilterChip{text: "us-east-1"}
                            }
                            region_option_1_row := View{
                                width: Fill height: 26 flow: Right spacing: 4 align: Align{y: 0.5} cursor: MouseCursor.Hand
                                View{width: 3 height: 18 euwest_mark := RailMark{}}
                                euwest_button := FilterChip{text: "eu-west-1"}
                            }

                            View{width: Fill height: theme.space_2}
                            View{width: Fill height: Fit flow: Right align: Align{y: 0.5}
                                kind_heading := SectionLabel{width: Fill text: "KINDS"}
                                kind_browse := ViewTab{width: Fit height: 22 text: "See all" visible: false draw_text.color: mod.tokens.text_link}
                            }
                            kind_option_0_row := View{
                                width: Fill height: 26 flow: Right spacing: 4 align: Align{y: 0.5} cursor: MouseCursor.Hand
                                View{width: 3 height: 18 ec2_mark := RailMark{}}
                                ec2_button := FilterChip{text: "ec2"}
                            }
                            kind_option_1_row := View{
                                width: Fill height: 26 flow: Right spacing: 4 align: Align{y: 0.5} cursor: MouseCursor.Hand
                                View{width: 3 height: 18 s3_mark := RailMark{}}
                                s3_button := FilterChip{text: "s3"}
                            }
                            kind_option_2_row := View{
                                width: Fill height: 26 flow: Right spacing: 4 align: Align{y: 0.5} cursor: MouseCursor.Hand
                                View{width: 3 height: 18 rds_mark := RailMark{}}
                                rds_button := FilterChip{text: "rds"}
                            }
                            kind_option_3_row := View{
                                width: Fill height: 26 flow: Right spacing: 4 align: Align{y: 0.5} cursor: MouseCursor.Hand
                                View{width: 3 height: 18 lambda_mark := RailMark{}}
                                lambda_button := FilterChip{text: "lambda"}
                            }
                            View{width: Fill height: theme.space_2}
                            changed_heading := SectionLabel{text: "CHANGED"}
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
                            View{width: Fill height: 8}
                            }
                            View{width: Fill height: 8}
                            saved_views := mod.widgets.InspectorAction{text: "Saved views"}
                            motion_toggle := mod.widgets.RailCheck{text: "Reduce motion"}
                            key_hint := Label{
                                width: Fill height: Fit
                                text: "Right-click for actions\nDouble-click for relationships"
                                draw_text.color: mod.tokens.text_subtle
                                draw_text.text_style: theme.font_body_s
                            }
                        }
                        }
                        b: View{
                        width: Fill height: Fill
                        inspector_split := mod.widgets.Sash{
                        width: Fill height: Fill
                        align: FromB(260.)
                        exact_floors: true
                        bar_reopens: false
                        size: 6.0
                        min_vertical: 320.
                        max_vertical: 220.
                        draw_bg +: {
                            color: mod.tokens.surface_hover
                            color_hover: mod.tokens.surface_selected
                            color_drag: mod.tokens.accent
                            color_focus: mod.tokens.accent
                            color_bg: mod.tokens.bg
                        }
                        a: SolidView{
                            width: Fill height: Fill
                            flow: Down spacing: 0
                            draw_bg.color: mod.tokens.bg

                            View{
                                width: Fill height: 60
                                flow: Right spacing: theme.space_2
                                padding: Inset{left: 28, right: 24, top: theme.space_3, bottom: theme.space_2}
                                align: Align{y: 0.5}
                                inventory_workspace_title := Label{
                                    height: Fit
                                    text: "Inventory"
                                    draw_text.color: mod.tokens.text
                                    draw_text.text_style: theme.font_title_s
                                }
                                table_status := Label{
                                    width: Fill height: Fit
                                    max_lines: 1 text_overflow: Ellipsis
                                    text: ""
                                    draw_text.color: mod.tokens.text_secondary
                                    draw_text.text_style: theme.font_body_s
                                }
                                inventory_header_spacer := View{width: 1 height: 1}
                                estate_status := Label{
                                    width: Fill height: Fit
                                    visible: false
                                    max_lines: 1
                                    text_overflow: Ellipsis
                                    text: ""
                                    draw_text.color: mod.tokens.text_secondary
                                    draw_text.text_style: theme.font_body_s
                                }
                                estate_tag_search := mod.widgets.FilterInput{width: 210 height: 28 visible: false empty_text: "Filter tag key or value"}
                                estate_tags := ViewTab{visible: false text: "Shared tags"}
                                estate_open := mod.widgets.InspectorAction{visible: false text: "Relationships"}
                                estate_limit := mod.widgets.InspectorAction{visible: false text: "12k view"}
                                estate_fit := mod.widgets.InspectorAction{visible: false text: "Fit"}
                                details_toggle := ViewTab{visible: false text: "Details"}
                                export_csv := ViewTab{visible: false text: "Export CSV"}
                                refresh_button := mod.widgets.RefreshTab{text: "Refresh"}
                                sql_toggle := ViewTab{text: "SQL"}
                                search_box := View{width: 220 height: 30 flow: Overlay align: Align{x: 0.0 y: 0.5}
                                    search_input := mod.widgets.FilterInput{width: Fill height: 30 padding: Inset{left: 30 right: 8 top: 0 bottom: 0} empty_text: "Find name or ID · Ctrl K"}
                                    search_icon := mod.widgets.IconSearch{margin: Inset{left: 9}}
                                }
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

                            active_tags_bar := View{
                                width: Fill height: Fit visible: false
                                flow: Right spacing: 8 align: Align{y: 0.5}
                                padding: Inset{left: 28 right: 24 bottom: 10}
                                active_tags_label := Label{
                                    width: Fill height: Fit max_lines: 2 text_overflow: Ellipsis text: ""
                                    draw_text.color: mod.tokens.text_link
                                    draw_text.text_style: theme.font_body_s
                                }
                                remove_last_tag := ViewTab{text: "Remove last"}
                                clear_tags := ViewTab{text: "Clear tags"}
                            }

                            SolidView{
                                width: Fill height: 38
                                flow: Right spacing: 0
                                padding: Inset{left: theme.space_6, right: theme.space_6, top: 0 bottom: 0}
                                align: Align{y: 0.5}
                                draw_bg.color: mod.tokens.surface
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
                            SolidView{width: Fill height: 1 draw_bg.color: mod.tokens.surface_hover}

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
                                    CachedView{
                                        width: Fill height: Fit flow: Down spacing: theme.space_1
                                        ScrollXView{width: Fill height: Fit
                                        View{
                                            width: Fill height: Fit
                                            flow: Flow.Right spacing: 8
                                            align: Align{y: 0.5}
                                            map_filters := View{
                                                width: Fit height: Fit
                                                flow: Right spacing: 8
                                                align: Align{y: 0.5}
                                                map_back := mod.widgets.InspectorAction{
                                    text: "Back"
                                    icon_walk: Walk{width: 12. height: 12.}
                                    draw_icon +: {svg: crate_resource("makepad_widgets:resources/icons/back.svg")}
                                }
                                                map_direction := mod.widgets.Select{
                                                    options: ["All directions", "Incoming", "Outgoing"]
                                                    placeholder: "All directions"
                                                }
                                                map_relation := mod.widgets.FilterInput{width: 184 height: 30 empty_text: "Filter relationship"}
                                            }
                                            fit_graph := mod.widgets.InspectorAction{text: "Fit"}
                                            trace_graph := mod.widgets.InspectorAction{text: "Trace"}
                                            map_focus := mod.widgets.InspectorAction{text: "Map focus"}
                                            explore_divider := View{
                                                width: 1 height: 22
                                                show_bg: true
                                                draw_bg.color: mod.tokens.surface_raised
                                            }
                                            explore_expand := mod.widgets.InspectorAction{text: "Expand"}
                                            explore_collapse := mod.widgets.InspectorAction{text: "Collapse"}
                                            explore_pin := mod.widgets.InspectorAction{text: "Pin"}
                                            explore_reset := mod.widgets.InspectorAction{text: "Start over"}
                                        }
                                        }
                                        explore_bar := View{
                                            width: Fill height: Fit
                                            flow: Flow.Right{wrap: true} spacing: 8
                                            align: Align{y: 0.5}
                                            explore_retry := mod.widgets.InspectorAction{text: "Retry" visible: false}
                                            explore_status := Label{
                                                width: Fill height: Fit
                                                max_lines: 1
                                                text_overflow: Ellipsis
                                                text: ""
                                                draw_text.color: mod.tokens.text_secondary
                                                draw_text.text_style: theme.font_body_s
                                            }
                                            explore_panel_toggle := mod.widgets.InspectorAction{
                                                text: "Panel"
                                                icon_walk: Walk{width: 12. height: 12.}
                                                draw_icon +: {svg: crate_resource("self:resources/icons/panel.svg")}
                                            }
                                            explore_trail := View{
                                                width: Fit height: Fit
                                                flow: Flow.Right{wrap: true} spacing: 4
                                                align: Align{y: 0.5}
                                                explore_trail_more := Label{
                                                    width: Fit height: Fit
                                                    text: "…" visible: false
                                                    draw_text.color: mod.tokens.text_muted
                                                }
                                            explore_crumb_0 := mod.widgets.InspectorAction{text: "" visible: false}
                                            explore_crumb_1 := mod.widgets.InspectorAction{text: "" visible: false}
                                            explore_crumb_2 := mod.widgets.InspectorAction{text: "" visible: false}
                                            explore_crumb_3 := mod.widgets.InspectorAction{text: "" visible: false}
                                            explore_crumb_4 := mod.widgets.InspectorAction{text: "" visible: false}
                                            explore_crumb_5 := mod.widgets.InspectorAction{text: "" visible: false}
                                            explore_crumb_6 := mod.widgets.InspectorAction{text: "" visible: false}
                                            explore_crumb_7 := mod.widgets.InspectorAction{text: "" visible: false}
                                            }
                                        }
                                        analysis_strip := RoundedView{
                                            width: Fill height: Fit
                                            flow: Down spacing: 6
                                            padding: Inset{left: 10 right: 10 top: 6 bottom: 6}
                                            draw_bg.color: mod.tokens.surface_raised
                                            draw_bg.border_radius: 9
                                            ScrollXView{width: Fill height: Fit
                                            View{
                                                width: Fill height: Fit
                                                flow: Flow.Right spacing: 6
                                                align: Align{y: 0.5}
                                                Label{text: "Path" draw_text.color: mod.tokens.text draw_text.text_style: theme.font_bold}
                                                path_start := mod.widgets.InspectorAction{text: "Set start"}
                                                path_target := mod.widgets.InspectorAction{text: "Set target"}
                                                path_run := mod.widgets.InspectorAction{text: "Find path"}
                                                path_clear := mod.widgets.InspectorAction{text: "Clear"}
                                                path_copy := mod.widgets.InspectorAction{text: "Copy path"}
                                                View{width: 12 height: 1}
                                                Label{text: "Impact" draw_text.color: mod.tokens.text draw_text.text_style: theme.font_bold}
                                                impact_run := mod.widgets.InspectorAction{text: "Trace incoming"}
                                                impact_copy := mod.widgets.InspectorAction{text: "Copy evidence"}
                                                impact_clear := mod.widgets.InspectorAction{text: "Clear"}
                                            }
                                            }
                                            path_controls := View{
                                                width: Fill height: Fit visible: false
                                                flow: Down spacing: 4
                                                View{width: Fill height: Fit flow: Right spacing: 10
                                                    path_from_label := Label{width: Fill height: Fit max_lines: 1 text: "Start · not set" text_overflow: Ellipsis draw_text.color: mod.tokens.info}
                                                    path_reverse := mod.widgets.InspectorAction{text: "Swap & trace"}
                                                    path_to_label := Label{width: Fill height: Fit max_lines: 1 text: "Target · not set" text_overflow: Ellipsis draw_text.color: mod.tokens.info}
                                                }
                                                path_status := Label{width: Fill height: Fit max_lines: 2 text_overflow: Ellipsis text: "" draw_text.color: mod.tokens.text_muted}
                                                path_chain := Label{
                                                    width: Fill height: Fit visible: false
                                                    max_lines: 2
                                                    text_overflow: Ellipsis text: ""
                                                    draw_text.color: mod.tokens.success
                                                    draw_text.text_style: theme.font_code
                                                }
                                            }
                                            impact_controls := View{
                                                width: Fill height: Fit visible: false
                                                impact_status := Label{
                                                    width: Fill height: Fit max_lines: 2 text_overflow: Ellipsis
                                                    text: "" draw_text.color: mod.tokens.success
                                                    draw_text.text_style: theme.font_body_s
                                                }
                                            }
                                        }
                                    }
                                    explore_work := View{
                                        width: Fill height: Fill
                                        flow: Right spacing: 10
                                    View{
                                        width: Fill height: Fill new_batch: true
                                        flow: Overlay
                                        dag := mod.widgets.DagView{width: Fill height: Fill}
                                        View{
                                            width: Fill height: Fill
                                            flow: Down
                                            align: Align{x: 0.0 y: 1.0}
                                            padding: Inset{left: 12 bottom: 8}
                                            map_gesture_hint := Label{
                                                width: Fit height: Fit
                                                text: "Drag to pan · Scroll to zoom · Right-click for actions · Double-click to expand"
                                                draw_text.color: mod.tokens.text_muted
                                                draw_text.text_style: theme.font_body_s
                                            }
                                        }
                                    }
                                    explore_panel := RoundedView{
                                        width: 260 height: Fill visible: false
                                        flow: Down
                                        padding: Inset{left: 16 right: 16 top: 16 bottom: 12}
                                        draw_bg.color: mod.tokens.surface
                                        draw_bg.border_color: mod.tokens.border_subtle
                                        draw_bg.border_size: 1.0
                                        draw_bg.border_radius: 9.0
                                        ScrollYView{
                                            width: Fill height: Fill
                                            flow: Down spacing: 14
                                            edge_card := RoundedView{
                                                width: Fill height: Fit visible: false
                                                flow: Down spacing: 6
                                                padding: Inset{left: 12 right: 12 top: 10 bottom: 10}
                                                draw_bg.color: mod.tokens.surface_raised
                                                draw_bg.border_color: mod.tokens.border_subtle
                                                draw_bg.border_size: 1.0
                                                draw_bg.border_radius: 7.0
                                                edge_card_relation := Label{width: Fill height: Fit max_lines: 2 text_overflow: Ellipsis text: "" draw_text.color: mod.tokens.text_strong draw_text.text_style: theme.font_bold}
                                                edge_card_source := Label{width: Fill height: Fit max_lines: 2 text_overflow: Ellipsis text: "" draw_text.color: mod.tokens.text_muted draw_text.text_style: theme.font_body_s}
                                                View{width: Fill height: Fit flow: Flow.Right{wrap: true} spacing: 6
                                                    edge_card_explore_from := mod.widgets.InspectorAction{text: "Explore from"}
                                                    edge_card_explore_to := mod.widgets.InspectorAction{text: "Explore to"}
                                                }
                                            }
                                            explore_neighbours_block := View{width: Fill height: Fit flow: Down spacing: 0
                                            explore_neighbours_toggle := ButtonFlatter{width: Fill height: 24 padding: Inset{left: 0 right: 0} align: Align{x: 0.0 y: 0.5} text: "▾ NEIGHBOURS" draw_text +: {color: mod.tokens.text_muted} draw_text.text_style: theme.font_bold{font_size: theme.type_label_s_size}}
                                            explore_neighbours := View{
                                                width: Fill height: Fit flow: Down spacing: 6
                                                neighbour_note := Label{width: Fill height: Fit max_lines: 2 text_overflow: Ellipsis text: "" draw_text.color: mod.tokens.text_muted draw_text.text_style: theme.font_body_s}
                                                neighbour_expand := mod.widgets.InspectorAction{text: "Expand" visible: false}
                                                neighbour_row_0 := View{
                                                    width: Fill height: Fit visible: false flow: Down spacing: 2 align: Align{y: 0.5}
                                                    View{width: Fill height: Fit flow: Right spacing: 6 align: Align{y: 0.5}
                                                        neighbour_kind_0 := Label{width: Fill height: Fit max_lines: 1 text_overflow: Ellipsis text: "" draw_text.color: mod.tokens.text_secondary draw_text.text_style: theme.font_body_s}
                                                        neighbour_count_0 := Label{width: Fit height: Fit text: "" draw_text.color: mod.tokens.text_muted draw_text.text_style: theme.font_body_s}
                                                    }
                                                    View{width: Fill height: Fit flow: Right spacing: 6 align: Align{y: 0.5}
                                                        neighbour_relation_0 := RoundedView{width: Fill height: Fit padding: Inset{left: 5 right: 5 top: 1 bottom: 1} draw_bg.color: mod.tokens.surface_raised draw_bg.border_radius: 4.0
                                                            neighbour_relation_text_0 := Label{width: Fill height: Fit max_lines: 1 text_overflow: Ellipsis text: "" draw_text.color: mod.tokens.text_secondary draw_text.text_style: theme.font_code}
                                                        }
                                                        neighbour_add_0 := ButtonFlatter{width: Fit height: 22 text: "Add" visible: false draw_text +: {color: mod.tokens.text_link color_hover: mod.tokens.text_strong}}
                                                    }
                                                }
                                                neighbour_row_1 := View{
                                                    width: Fill height: Fit visible: false flow: Down spacing: 2 align: Align{y: 0.5}
                                                    View{width: Fill height: Fit flow: Right spacing: 6 align: Align{y: 0.5}
                                                        neighbour_kind_1 := Label{width: Fill height: Fit max_lines: 1 text_overflow: Ellipsis text: "" draw_text.color: mod.tokens.text_secondary draw_text.text_style: theme.font_body_s}
                                                        neighbour_count_1 := Label{width: Fit height: Fit text: "" draw_text.color: mod.tokens.text_muted draw_text.text_style: theme.font_body_s}
                                                    }
                                                    View{width: Fill height: Fit flow: Right spacing: 6 align: Align{y: 0.5}
                                                        neighbour_relation_1 := RoundedView{width: Fill height: Fit padding: Inset{left: 5 right: 5 top: 1 bottom: 1} draw_bg.color: mod.tokens.surface_raised draw_bg.border_radius: 4.0
                                                            neighbour_relation_text_1 := Label{width: Fill height: Fit max_lines: 1 text_overflow: Ellipsis text: "" draw_text.color: mod.tokens.text_secondary draw_text.text_style: theme.font_code}
                                                        }
                                                        neighbour_add_1 := ButtonFlatter{width: Fit height: 22 text: "Add" visible: false draw_text +: {color: mod.tokens.text_link color_hover: mod.tokens.text_strong}}
                                                    }
                                                }
                                                neighbour_row_2 := View{
                                                    width: Fill height: Fit visible: false flow: Down spacing: 2 align: Align{y: 0.5}
                                                    View{width: Fill height: Fit flow: Right spacing: 6 align: Align{y: 0.5}
                                                        neighbour_kind_2 := Label{width: Fill height: Fit max_lines: 1 text_overflow: Ellipsis text: "" draw_text.color: mod.tokens.text_secondary draw_text.text_style: theme.font_body_s}
                                                        neighbour_count_2 := Label{width: Fit height: Fit text: "" draw_text.color: mod.tokens.text_muted draw_text.text_style: theme.font_body_s}
                                                    }
                                                    View{width: Fill height: Fit flow: Right spacing: 6 align: Align{y: 0.5}
                                                        neighbour_relation_2 := RoundedView{width: Fill height: Fit padding: Inset{left: 5 right: 5 top: 1 bottom: 1} draw_bg.color: mod.tokens.surface_raised draw_bg.border_radius: 4.0
                                                            neighbour_relation_text_2 := Label{width: Fill height: Fit max_lines: 1 text_overflow: Ellipsis text: "" draw_text.color: mod.tokens.text_secondary draw_text.text_style: theme.font_code}
                                                        }
                                                        neighbour_add_2 := ButtonFlatter{width: Fit height: 22 text: "Add" visible: false draw_text +: {color: mod.tokens.text_link color_hover: mod.tokens.text_strong}}
                                                    }
                                                }
                                                neighbour_row_3 := View{
                                                    width: Fill height: Fit visible: false flow: Down spacing: 2 align: Align{y: 0.5}
                                                    View{width: Fill height: Fit flow: Right spacing: 6 align: Align{y: 0.5}
                                                        neighbour_kind_3 := Label{width: Fill height: Fit max_lines: 1 text_overflow: Ellipsis text: "" draw_text.color: mod.tokens.text_secondary draw_text.text_style: theme.font_body_s}
                                                        neighbour_count_3 := Label{width: Fit height: Fit text: "" draw_text.color: mod.tokens.text_muted draw_text.text_style: theme.font_body_s}
                                                    }
                                                    View{width: Fill height: Fit flow: Right spacing: 6 align: Align{y: 0.5}
                                                        neighbour_relation_3 := RoundedView{width: Fill height: Fit padding: Inset{left: 5 right: 5 top: 1 bottom: 1} draw_bg.color: mod.tokens.surface_raised draw_bg.border_radius: 4.0
                                                            neighbour_relation_text_3 := Label{width: Fill height: Fit max_lines: 1 text_overflow: Ellipsis text: "" draw_text.color: mod.tokens.text_secondary draw_text.text_style: theme.font_code}
                                                        }
                                                        neighbour_add_3 := ButtonFlatter{width: Fit height: 22 text: "Add" visible: false draw_text +: {color: mod.tokens.text_link color_hover: mod.tokens.text_strong}}
                                                    }
                                                }
                                                neighbour_row_4 := View{
                                                    width: Fill height: Fit visible: false flow: Down spacing: 2 align: Align{y: 0.5}
                                                    View{width: Fill height: Fit flow: Right spacing: 6 align: Align{y: 0.5}
                                                        neighbour_kind_4 := Label{width: Fill height: Fit max_lines: 1 text_overflow: Ellipsis text: "" draw_text.color: mod.tokens.text_secondary draw_text.text_style: theme.font_body_s}
                                                        neighbour_count_4 := Label{width: Fit height: Fit text: "" draw_text.color: mod.tokens.text_muted draw_text.text_style: theme.font_body_s}
                                                    }
                                                    View{width: Fill height: Fit flow: Right spacing: 6 align: Align{y: 0.5}
                                                        neighbour_relation_4 := RoundedView{width: Fill height: Fit padding: Inset{left: 5 right: 5 top: 1 bottom: 1} draw_bg.color: mod.tokens.surface_raised draw_bg.border_radius: 4.0
                                                            neighbour_relation_text_4 := Label{width: Fill height: Fit max_lines: 1 text_overflow: Ellipsis text: "" draw_text.color: mod.tokens.text_secondary draw_text.text_style: theme.font_code}
                                                        }
                                                        neighbour_add_4 := ButtonFlatter{width: Fit height: 22 text: "Add" visible: false draw_text +: {color: mod.tokens.text_link color_hover: mod.tokens.text_strong}}
                                                    }
                                                }
                                                neighbour_row_5 := View{
                                                    width: Fill height: Fit visible: false flow: Down spacing: 2 align: Align{y: 0.5}
                                                    View{width: Fill height: Fit flow: Right spacing: 6 align: Align{y: 0.5}
                                                        neighbour_kind_5 := Label{width: Fill height: Fit max_lines: 1 text_overflow: Ellipsis text: "" draw_text.color: mod.tokens.text_secondary draw_text.text_style: theme.font_body_s}
                                                        neighbour_count_5 := Label{width: Fit height: Fit text: "" draw_text.color: mod.tokens.text_muted draw_text.text_style: theme.font_body_s}
                                                    }
                                                    View{width: Fill height: Fit flow: Right spacing: 6 align: Align{y: 0.5}
                                                        neighbour_relation_5 := RoundedView{width: Fill height: Fit padding: Inset{left: 5 right: 5 top: 1 bottom: 1} draw_bg.color: mod.tokens.surface_raised draw_bg.border_radius: 4.0
                                                            neighbour_relation_text_5 := Label{width: Fill height: Fit max_lines: 1 text_overflow: Ellipsis text: "" draw_text.color: mod.tokens.text_secondary draw_text.text_style: theme.font_code}
                                                        }
                                                        neighbour_add_5 := ButtonFlatter{width: Fit height: 22 text: "Add" visible: false draw_text +: {color: mod.tokens.text_link color_hover: mod.tokens.text_strong}}
                                                    }
                                                }
                                                neighbour_row_6 := View{
                                                    width: Fill height: Fit visible: false flow: Down spacing: 2 align: Align{y: 0.5}
                                                    View{width: Fill height: Fit flow: Right spacing: 6 align: Align{y: 0.5}
                                                        neighbour_kind_6 := Label{width: Fill height: Fit max_lines: 1 text_overflow: Ellipsis text: "" draw_text.color: mod.tokens.text_secondary draw_text.text_style: theme.font_body_s}
                                                        neighbour_count_6 := Label{width: Fit height: Fit text: "" draw_text.color: mod.tokens.text_muted draw_text.text_style: theme.font_body_s}
                                                    }
                                                    View{width: Fill height: Fit flow: Right spacing: 6 align: Align{y: 0.5}
                                                        neighbour_relation_6 := RoundedView{width: Fill height: Fit padding: Inset{left: 5 right: 5 top: 1 bottom: 1} draw_bg.color: mod.tokens.surface_raised draw_bg.border_radius: 4.0
                                                            neighbour_relation_text_6 := Label{width: Fill height: Fit max_lines: 1 text_overflow: Ellipsis text: "" draw_text.color: mod.tokens.text_secondary draw_text.text_style: theme.font_code}
                                                        }
                                                        neighbour_add_6 := ButtonFlatter{width: Fit height: 22 text: "Add" visible: false draw_text +: {color: mod.tokens.text_link color_hover: mod.tokens.text_strong}}
                                                    }
                                                }
                                                neighbour_row_7 := View{
                                                    width: Fill height: Fit visible: false flow: Down spacing: 2 align: Align{y: 0.5}
                                                    View{width: Fill height: Fit flow: Right spacing: 6 align: Align{y: 0.5}
                                                        neighbour_kind_7 := Label{width: Fill height: Fit max_lines: 1 text_overflow: Ellipsis text: "" draw_text.color: mod.tokens.text_secondary draw_text.text_style: theme.font_body_s}
                                                        neighbour_count_7 := Label{width: Fit height: Fit text: "" draw_text.color: mod.tokens.text_muted draw_text.text_style: theme.font_body_s}
                                                    }
                                                    View{width: Fill height: Fit flow: Right spacing: 6 align: Align{y: 0.5}
                                                        neighbour_relation_7 := RoundedView{width: Fill height: Fit padding: Inset{left: 5 right: 5 top: 1 bottom: 1} draw_bg.color: mod.tokens.surface_raised draw_bg.border_radius: 4.0
                                                            neighbour_relation_text_7 := Label{width: Fill height: Fit max_lines: 1 text_overflow: Ellipsis text: "" draw_text.color: mod.tokens.text_secondary draw_text.text_style: theme.font_code}
                                                        }
                                                        neighbour_add_7 := ButtonFlatter{width: Fit height: 22 text: "Add" visible: false draw_text +: {color: mod.tokens.text_link color_hover: mod.tokens.text_strong}}
                                                    }
                                                }
                                                neighbour_row_8 := View{
                                                    width: Fill height: Fit visible: false flow: Down spacing: 2 align: Align{y: 0.5}
                                                    View{width: Fill height: Fit flow: Right spacing: 6 align: Align{y: 0.5}
                                                        neighbour_kind_8 := Label{width: Fill height: Fit max_lines: 1 text_overflow: Ellipsis text: "" draw_text.color: mod.tokens.text_secondary draw_text.text_style: theme.font_body_s}
                                                        neighbour_count_8 := Label{width: Fit height: Fit text: "" draw_text.color: mod.tokens.text_muted draw_text.text_style: theme.font_body_s}
                                                    }
                                                    View{width: Fill height: Fit flow: Right spacing: 6 align: Align{y: 0.5}
                                                        neighbour_relation_8 := RoundedView{width: Fill height: Fit padding: Inset{left: 5 right: 5 top: 1 bottom: 1} draw_bg.color: mod.tokens.surface_raised draw_bg.border_radius: 4.0
                                                            neighbour_relation_text_8 := Label{width: Fill height: Fit max_lines: 1 text_overflow: Ellipsis text: "" draw_text.color: mod.tokens.text_secondary draw_text.text_style: theme.font_code}
                                                        }
                                                        neighbour_add_8 := ButtonFlatter{width: Fit height: 22 text: "Add" visible: false draw_text +: {color: mod.tokens.text_link color_hover: mod.tokens.text_strong}}
                                                    }
                                                }
                                                neighbour_row_9 := View{
                                                    width: Fill height: Fit visible: false flow: Down spacing: 2 align: Align{y: 0.5}
                                                    View{width: Fill height: Fit flow: Right spacing: 6 align: Align{y: 0.5}
                                                        neighbour_kind_9 := Label{width: Fill height: Fit max_lines: 1 text_overflow: Ellipsis text: "" draw_text.color: mod.tokens.text_secondary draw_text.text_style: theme.font_body_s}
                                                        neighbour_count_9 := Label{width: Fit height: Fit text: "" draw_text.color: mod.tokens.text_muted draw_text.text_style: theme.font_body_s}
                                                    }
                                                    View{width: Fill height: Fit flow: Right spacing: 6 align: Align{y: 0.5}
                                                        neighbour_relation_9 := RoundedView{width: Fill height: Fit padding: Inset{left: 5 right: 5 top: 1 bottom: 1} draw_bg.color: mod.tokens.surface_raised draw_bg.border_radius: 4.0
                                                            neighbour_relation_text_9 := Label{width: Fill height: Fit max_lines: 1 text_overflow: Ellipsis text: "" draw_text.color: mod.tokens.text_secondary draw_text.text_style: theme.font_code}
                                                        }
                                                        neighbour_add_9 := ButtonFlatter{width: Fit height: 22 text: "Add" visible: false draw_text +: {color: mod.tokens.text_link color_hover: mod.tokens.text_strong}}
                                                    }
                                                }
                                                neighbour_row_10 := View{
                                                    width: Fill height: Fit visible: false flow: Down spacing: 2 align: Align{y: 0.5}
                                                    View{width: Fill height: Fit flow: Right spacing: 6 align: Align{y: 0.5}
                                                        neighbour_kind_10 := Label{width: Fill height: Fit max_lines: 1 text_overflow: Ellipsis text: "" draw_text.color: mod.tokens.text_secondary draw_text.text_style: theme.font_body_s}
                                                        neighbour_count_10 := Label{width: Fit height: Fit text: "" draw_text.color: mod.tokens.text_muted draw_text.text_style: theme.font_body_s}
                                                    }
                                                    View{width: Fill height: Fit flow: Right spacing: 6 align: Align{y: 0.5}
                                                        neighbour_relation_10 := RoundedView{width: Fill height: Fit padding: Inset{left: 5 right: 5 top: 1 bottom: 1} draw_bg.color: mod.tokens.surface_raised draw_bg.border_radius: 4.0
                                                            neighbour_relation_text_10 := Label{width: Fill height: Fit max_lines: 1 text_overflow: Ellipsis text: "" draw_text.color: mod.tokens.text_secondary draw_text.text_style: theme.font_code}
                                                        }
                                                        neighbour_add_10 := ButtonFlatter{width: Fit height: 22 text: "Add" visible: false draw_text +: {color: mod.tokens.text_link color_hover: mod.tokens.text_strong}}
                                                    }
                                                }
                                                neighbour_row_11 := View{
                                                    width: Fill height: Fit visible: false flow: Down spacing: 2 align: Align{y: 0.5}
                                                    View{width: Fill height: Fit flow: Right spacing: 6 align: Align{y: 0.5}
                                                        neighbour_kind_11 := Label{width: Fill height: Fit max_lines: 1 text_overflow: Ellipsis text: "" draw_text.color: mod.tokens.text_secondary draw_text.text_style: theme.font_body_s}
                                                        neighbour_count_11 := Label{width: Fit height: Fit text: "" draw_text.color: mod.tokens.text_muted draw_text.text_style: theme.font_body_s}
                                                    }
                                                    View{width: Fill height: Fit flow: Right spacing: 6 align: Align{y: 0.5}
                                                        neighbour_relation_11 := RoundedView{width: Fill height: Fit padding: Inset{left: 5 right: 5 top: 1 bottom: 1} draw_bg.color: mod.tokens.surface_raised draw_bg.border_radius: 4.0
                                                            neighbour_relation_text_11 := Label{width: Fill height: Fit max_lines: 1 text_overflow: Ellipsis text: "" draw_text.color: mod.tokens.text_secondary draw_text.text_style: theme.font_code}
                                                        }
                                                        neighbour_add_11 := ButtonFlatter{width: Fit height: 22 text: "Add" visible: false draw_text +: {color: mod.tokens.text_link color_hover: mod.tokens.text_strong}}
                                                    }
                                                }
                                                neighbour_more := Label{width: Fill height: Fit visible: false text: "" draw_text.color: mod.tokens.text_muted draw_text.text_style: theme.font_body_s}
                                                neighbour_add_all := ButtonFlatter{width: Fit height: 22 text: "Add one page of each" draw_text +: {color: mod.tokens.text_link color_hover: mod.tokens.text_strong}}
                                            }
                                            }
                                            SolidView{width: Fill height: 1 draw_bg.color: mod.tokens.border_subtle}
                                            explore_legend_toggle := ButtonFlatter{width: Fill height: 24 padding: Inset{left: 0 right: 0} align: Align{x: 0.0 y: 0.5} text: "▾ LEGEND" draw_text +: {color: mod.tokens.text_muted} draw_text.text_style: theme.font_bold{font_size: theme.type_label_s_size}}
                                            explore_legend := View{
                                                width: Fill height: Fit flow: Down spacing: 2
                                                legend_kind_row_0 := View{width: Fill height: 24 visible: false flow: Right spacing: 8 align: Align{y: 0.5}
                                                    legend_swatch_0 := RoundedView{width: 10 height: 10 draw_bg.border_radius: 3.0 draw_bg.color: mod.tokens.surface_hover}
                                                    legend_kind_name_0 := Label{width: Fill height: Fit max_lines: 1 text_overflow: Ellipsis text: "" draw_text.color: mod.tokens.text_secondary draw_text.text_style: theme.font_body_s}
                                                    legend_kind_count_0 := Label{width: Fit height: Fit text: "" draw_text.color: mod.tokens.text_muted draw_text.text_style: theme.font_body_s}
                                                    legend_kind_0 := ButtonFlatter{width: 44 height: 22 text: "Hide" draw_text +: {color: mod.tokens.text_link color_hover: mod.tokens.text_strong}}
                                                }
                                                legend_kind_row_1 := View{width: Fill height: 24 visible: false flow: Right spacing: 8 align: Align{y: 0.5}
                                                    legend_swatch_1 := RoundedView{width: 10 height: 10 draw_bg.border_radius: 3.0 draw_bg.color: mod.tokens.surface_hover}
                                                    legend_kind_name_1 := Label{width: Fill height: Fit max_lines: 1 text_overflow: Ellipsis text: "" draw_text.color: mod.tokens.text_secondary draw_text.text_style: theme.font_body_s}
                                                    legend_kind_count_1 := Label{width: Fit height: Fit text: "" draw_text.color: mod.tokens.text_muted draw_text.text_style: theme.font_body_s}
                                                    legend_kind_1 := ButtonFlatter{width: 44 height: 22 text: "Hide" draw_text +: {color: mod.tokens.text_link color_hover: mod.tokens.text_strong}}
                                                }
                                                legend_kind_row_2 := View{width: Fill height: 24 visible: false flow: Right spacing: 8 align: Align{y: 0.5}
                                                    legend_swatch_2 := RoundedView{width: 10 height: 10 draw_bg.border_radius: 3.0 draw_bg.color: mod.tokens.surface_hover}
                                                    legend_kind_name_2 := Label{width: Fill height: Fit max_lines: 1 text_overflow: Ellipsis text: "" draw_text.color: mod.tokens.text_secondary draw_text.text_style: theme.font_body_s}
                                                    legend_kind_count_2 := Label{width: Fit height: Fit text: "" draw_text.color: mod.tokens.text_muted draw_text.text_style: theme.font_body_s}
                                                    legend_kind_2 := ButtonFlatter{width: 44 height: 22 text: "Hide" draw_text +: {color: mod.tokens.text_link color_hover: mod.tokens.text_strong}}
                                                }
                                                legend_kind_row_3 := View{width: Fill height: 24 visible: false flow: Right spacing: 8 align: Align{y: 0.5}
                                                    legend_swatch_3 := RoundedView{width: 10 height: 10 draw_bg.border_radius: 3.0 draw_bg.color: mod.tokens.surface_hover}
                                                    legend_kind_name_3 := Label{width: Fill height: Fit max_lines: 1 text_overflow: Ellipsis text: "" draw_text.color: mod.tokens.text_secondary draw_text.text_style: theme.font_body_s}
                                                    legend_kind_count_3 := Label{width: Fit height: Fit text: "" draw_text.color: mod.tokens.text_muted draw_text.text_style: theme.font_body_s}
                                                    legend_kind_3 := ButtonFlatter{width: 44 height: 22 text: "Hide" draw_text +: {color: mod.tokens.text_link color_hover: mod.tokens.text_strong}}
                                                }
                                                legend_kind_row_4 := View{width: Fill height: 24 visible: false flow: Right spacing: 8 align: Align{y: 0.5}
                                                    legend_swatch_4 := RoundedView{width: 10 height: 10 draw_bg.border_radius: 3.0 draw_bg.color: mod.tokens.surface_hover}
                                                    legend_kind_name_4 := Label{width: Fill height: Fit max_lines: 1 text_overflow: Ellipsis text: "" draw_text.color: mod.tokens.text_secondary draw_text.text_style: theme.font_body_s}
                                                    legend_kind_count_4 := Label{width: Fit height: Fit text: "" draw_text.color: mod.tokens.text_muted draw_text.text_style: theme.font_body_s}
                                                    legend_kind_4 := ButtonFlatter{width: 44 height: 22 text: "Hide" draw_text +: {color: mod.tokens.text_link color_hover: mod.tokens.text_strong}}
                                                }
                                                legend_kind_row_5 := View{width: Fill height: 24 visible: false flow: Right spacing: 8 align: Align{y: 0.5}
                                                    legend_swatch_5 := RoundedView{width: 10 height: 10 draw_bg.border_radius: 3.0 draw_bg.color: mod.tokens.surface_hover}
                                                    legend_kind_name_5 := Label{width: Fill height: Fit max_lines: 1 text_overflow: Ellipsis text: "" draw_text.color: mod.tokens.text_secondary draw_text.text_style: theme.font_body_s}
                                                    legend_kind_count_5 := Label{width: Fit height: Fit text: "" draw_text.color: mod.tokens.text_muted draw_text.text_style: theme.font_body_s}
                                                    legend_kind_5 := ButtonFlatter{width: 44 height: 22 text: "Hide" draw_text +: {color: mod.tokens.text_link color_hover: mod.tokens.text_strong}}
                                                }
                                                legend_kind_row_6 := View{width: Fill height: 24 visible: false flow: Right spacing: 8 align: Align{y: 0.5}
                                                    legend_swatch_6 := RoundedView{width: 10 height: 10 draw_bg.border_radius: 3.0 draw_bg.color: mod.tokens.surface_hover}
                                                    legend_kind_name_6 := Label{width: Fill height: Fit max_lines: 1 text_overflow: Ellipsis text: "" draw_text.color: mod.tokens.text_secondary draw_text.text_style: theme.font_body_s}
                                                    legend_kind_count_6 := Label{width: Fit height: Fit text: "" draw_text.color: mod.tokens.text_muted draw_text.text_style: theme.font_body_s}
                                                    legend_kind_6 := ButtonFlatter{width: 44 height: 22 text: "Hide" draw_text +: {color: mod.tokens.text_link color_hover: mod.tokens.text_strong}}
                                                }
                                                legend_kind_row_7 := View{width: Fill height: 24 visible: false flow: Right spacing: 8 align: Align{y: 0.5}
                                                    legend_swatch_7 := RoundedView{width: 10 height: 10 draw_bg.border_radius: 3.0 draw_bg.color: mod.tokens.surface_hover}
                                                    legend_kind_name_7 := Label{width: Fill height: Fit max_lines: 1 text_overflow: Ellipsis text: "" draw_text.color: mod.tokens.text_secondary draw_text.text_style: theme.font_body_s}
                                                    legend_kind_count_7 := Label{width: Fit height: Fit text: "" draw_text.color: mod.tokens.text_muted draw_text.text_style: theme.font_body_s}
                                                    legend_kind_7 := ButtonFlatter{width: 44 height: 22 text: "Hide" draw_text +: {color: mod.tokens.text_link color_hover: mod.tokens.text_strong}}
                                                }
                                                legend_kind_row_8 := View{width: Fill height: 24 visible: false flow: Right spacing: 8 align: Align{y: 0.5}
                                                    legend_swatch_8 := RoundedView{width: 10 height: 10 draw_bg.border_radius: 3.0 draw_bg.color: mod.tokens.surface_hover}
                                                    legend_kind_name_8 := Label{width: Fill height: Fit max_lines: 1 text_overflow: Ellipsis text: "" draw_text.color: mod.tokens.text_secondary draw_text.text_style: theme.font_body_s}
                                                    legend_kind_count_8 := Label{width: Fit height: Fit text: "" draw_text.color: mod.tokens.text_muted draw_text.text_style: theme.font_body_s}
                                                    legend_kind_8 := ButtonFlatter{width: 44 height: 22 text: "Hide" draw_text +: {color: mod.tokens.text_link color_hover: mod.tokens.text_strong}}
                                                }
                                                legend_kind_row_9 := View{width: Fill height: 24 visible: false flow: Right spacing: 8 align: Align{y: 0.5}
                                                    legend_swatch_9 := RoundedView{width: 10 height: 10 draw_bg.border_radius: 3.0 draw_bg.color: mod.tokens.surface_hover}
                                                    legend_kind_name_9 := Label{width: Fill height: Fit max_lines: 1 text_overflow: Ellipsis text: "" draw_text.color: mod.tokens.text_secondary draw_text.text_style: theme.font_body_s}
                                                    legend_kind_count_9 := Label{width: Fit height: Fit text: "" draw_text.color: mod.tokens.text_muted draw_text.text_style: theme.font_body_s}
                                                    legend_kind_9 := ButtonFlatter{width: 44 height: 22 text: "Hide" draw_text +: {color: mod.tokens.text_link color_hover: mod.tokens.text_strong}}
                                                }
                                                legend_kind_row_10 := View{width: Fill height: 24 visible: false flow: Right spacing: 8 align: Align{y: 0.5}
                                                    legend_swatch_10 := RoundedView{width: 10 height: 10 draw_bg.border_radius: 3.0 draw_bg.color: mod.tokens.surface_hover}
                                                    legend_kind_name_10 := Label{width: Fill height: Fit max_lines: 1 text_overflow: Ellipsis text: "" draw_text.color: mod.tokens.text_secondary draw_text.text_style: theme.font_body_s}
                                                    legend_kind_count_10 := Label{width: Fit height: Fit text: "" draw_text.color: mod.tokens.text_muted draw_text.text_style: theme.font_body_s}
                                                    legend_kind_10 := ButtonFlatter{width: 44 height: 22 text: "Hide" draw_text +: {color: mod.tokens.text_link color_hover: mod.tokens.text_strong}}
                                                }
                                                legend_kind_row_11 := View{width: Fill height: 24 visible: false flow: Right spacing: 8 align: Align{y: 0.5}
                                                    legend_swatch_11 := RoundedView{width: 10 height: 10 draw_bg.border_radius: 3.0 draw_bg.color: mod.tokens.surface_hover}
                                                    legend_kind_name_11 := Label{width: Fill height: Fit max_lines: 1 text_overflow: Ellipsis text: "" draw_text.color: mod.tokens.text_secondary draw_text.text_style: theme.font_body_s}
                                                    legend_kind_count_11 := Label{width: Fit height: Fit text: "" draw_text.color: mod.tokens.text_muted draw_text.text_style: theme.font_body_s}
                                                    legend_kind_11 := ButtonFlatter{width: 44 height: 22 text: "Hide" draw_text +: {color: mod.tokens.text_link color_hover: mod.tokens.text_strong}}
                                                }
                                                legend_kind_row_12 := View{width: Fill height: 24 visible: false flow: Right spacing: 8 align: Align{y: 0.5}
                                                    legend_swatch_12 := RoundedView{width: 10 height: 10 draw_bg.border_radius: 3.0 draw_bg.color: mod.tokens.surface_hover}
                                                    legend_kind_name_12 := Label{width: Fill height: Fit max_lines: 1 text_overflow: Ellipsis text: "" draw_text.color: mod.tokens.text_secondary draw_text.text_style: theme.font_body_s}
                                                    legend_kind_count_12 := Label{width: Fit height: Fit text: "" draw_text.color: mod.tokens.text_muted draw_text.text_style: theme.font_body_s}
                                                    legend_kind_12 := ButtonFlatter{width: 44 height: 22 text: "Hide" draw_text +: {color: mod.tokens.text_link color_hover: mod.tokens.text_strong}}
                                                }
                                                legend_kind_row_13 := View{width: Fill height: 24 visible: false flow: Right spacing: 8 align: Align{y: 0.5}
                                                    legend_swatch_13 := RoundedView{width: 10 height: 10 draw_bg.border_radius: 3.0 draw_bg.color: mod.tokens.surface_hover}
                                                    legend_kind_name_13 := Label{width: Fill height: Fit max_lines: 1 text_overflow: Ellipsis text: "" draw_text.color: mod.tokens.text_secondary draw_text.text_style: theme.font_body_s}
                                                    legend_kind_count_13 := Label{width: Fit height: Fit text: "" draw_text.color: mod.tokens.text_muted draw_text.text_style: theme.font_body_s}
                                                    legend_kind_13 := ButtonFlatter{width: 44 height: 22 text: "Hide" draw_text +: {color: mod.tokens.text_link color_hover: mod.tokens.text_strong}}
                                                }
                                                legend_kind_row_14 := View{width: Fill height: 24 visible: false flow: Right spacing: 8 align: Align{y: 0.5}
                                                    legend_swatch_14 := RoundedView{width: 10 height: 10 draw_bg.border_radius: 3.0 draw_bg.color: mod.tokens.surface_hover}
                                                    legend_kind_name_14 := Label{width: Fill height: Fit max_lines: 1 text_overflow: Ellipsis text: "" draw_text.color: mod.tokens.text_secondary draw_text.text_style: theme.font_body_s}
                                                    legend_kind_count_14 := Label{width: Fit height: Fit text: "" draw_text.color: mod.tokens.text_muted draw_text.text_style: theme.font_body_s}
                                                    legend_kind_14 := ButtonFlatter{width: 44 height: 22 text: "Hide" draw_text +: {color: mod.tokens.text_link color_hover: mod.tokens.text_strong}}
                                                }
                                                legend_kind_row_15 := View{width: Fill height: 24 visible: false flow: Right spacing: 8 align: Align{y: 0.5}
                                                    legend_swatch_15 := RoundedView{width: 10 height: 10 draw_bg.border_radius: 3.0 draw_bg.color: mod.tokens.surface_hover}
                                                    legend_kind_name_15 := Label{width: Fill height: Fit max_lines: 1 text_overflow: Ellipsis text: "" draw_text.color: mod.tokens.text_secondary draw_text.text_style: theme.font_body_s}
                                                    legend_kind_count_15 := Label{width: Fit height: Fit text: "" draw_text.color: mod.tokens.text_muted draw_text.text_style: theme.font_body_s}
                                                    legend_kind_15 := ButtonFlatter{width: 44 height: 22 text: "Hide" draw_text +: {color: mod.tokens.text_link color_hover: mod.tokens.text_strong}}
                                                }
                                                legend_relation_row_0 := View{width: Fill height: 24 visible: false flow: Right spacing: 8 align: Align{y: 0.5}
                                                    legend_relation_name_0 := Label{width: Fill height: Fit max_lines: 1 text_overflow: Ellipsis text: "" draw_text.color: mod.tokens.text_secondary draw_text.text_style: theme.font_body_s}
                                                    legend_relation_count_0 := Label{width: Fit height: Fit text: "" draw_text.color: mod.tokens.text_muted draw_text.text_style: theme.font_body_s}
                                                    legend_relation_0 := ButtonFlatter{width: 44 height: 22 text: "Hide" draw_text +: {color: mod.tokens.text_link color_hover: mod.tokens.text_strong}}
                                                }
                                                legend_relation_row_1 := View{width: Fill height: 24 visible: false flow: Right spacing: 8 align: Align{y: 0.5}
                                                    legend_relation_name_1 := Label{width: Fill height: Fit max_lines: 1 text_overflow: Ellipsis text: "" draw_text.color: mod.tokens.text_secondary draw_text.text_style: theme.font_body_s}
                                                    legend_relation_count_1 := Label{width: Fit height: Fit text: "" draw_text.color: mod.tokens.text_muted draw_text.text_style: theme.font_body_s}
                                                    legend_relation_1 := ButtonFlatter{width: 44 height: 22 text: "Hide" draw_text +: {color: mod.tokens.text_link color_hover: mod.tokens.text_strong}}
                                                }
                                                legend_relation_row_2 := View{width: Fill height: 24 visible: false flow: Right spacing: 8 align: Align{y: 0.5}
                                                    legend_relation_name_2 := Label{width: Fill height: Fit max_lines: 1 text_overflow: Ellipsis text: "" draw_text.color: mod.tokens.text_secondary draw_text.text_style: theme.font_body_s}
                                                    legend_relation_count_2 := Label{width: Fit height: Fit text: "" draw_text.color: mod.tokens.text_muted draw_text.text_style: theme.font_body_s}
                                                    legend_relation_2 := ButtonFlatter{width: 44 height: 22 text: "Hide" draw_text +: {color: mod.tokens.text_link color_hover: mod.tokens.text_strong}}
                                                }
                                                legend_relation_row_3 := View{width: Fill height: 24 visible: false flow: Right spacing: 8 align: Align{y: 0.5}
                                                    legend_relation_name_3 := Label{width: Fill height: Fit max_lines: 1 text_overflow: Ellipsis text: "" draw_text.color: mod.tokens.text_secondary draw_text.text_style: theme.font_body_s}
                                                    legend_relation_count_3 := Label{width: Fit height: Fit text: "" draw_text.color: mod.tokens.text_muted draw_text.text_style: theme.font_body_s}
                                                    legend_relation_3 := ButtonFlatter{width: 44 height: 22 text: "Hide" draw_text +: {color: mod.tokens.text_link color_hover: mod.tokens.text_strong}}
                                                }
                                                legend_relation_row_4 := View{width: Fill height: 24 visible: false flow: Right spacing: 8 align: Align{y: 0.5}
                                                    legend_relation_name_4 := Label{width: Fill height: Fit max_lines: 1 text_overflow: Ellipsis text: "" draw_text.color: mod.tokens.text_secondary draw_text.text_style: theme.font_body_s}
                                                    legend_relation_count_4 := Label{width: Fit height: Fit text: "" draw_text.color: mod.tokens.text_muted draw_text.text_style: theme.font_body_s}
                                                    legend_relation_4 := ButtonFlatter{width: 44 height: 22 text: "Hide" draw_text +: {color: mod.tokens.text_link color_hover: mod.tokens.text_strong}}
                                                }
                                                legend_relation_row_5 := View{width: Fill height: 24 visible: false flow: Right spacing: 8 align: Align{y: 0.5}
                                                    legend_relation_name_5 := Label{width: Fill height: Fit max_lines: 1 text_overflow: Ellipsis text: "" draw_text.color: mod.tokens.text_secondary draw_text.text_style: theme.font_body_s}
                                                    legend_relation_count_5 := Label{width: Fit height: Fit text: "" draw_text.color: mod.tokens.text_muted draw_text.text_style: theme.font_body_s}
                                                    legend_relation_5 := ButtonFlatter{width: 44 height: 22 text: "Hide" draw_text +: {color: mod.tokens.text_link color_hover: mod.tokens.text_strong}}
                                                }
                                                legend_relation_row_6 := View{width: Fill height: 24 visible: false flow: Right spacing: 8 align: Align{y: 0.5}
                                                    legend_relation_name_6 := Label{width: Fill height: Fit max_lines: 1 text_overflow: Ellipsis text: "" draw_text.color: mod.tokens.text_secondary draw_text.text_style: theme.font_body_s}
                                                    legend_relation_count_6 := Label{width: Fit height: Fit text: "" draw_text.color: mod.tokens.text_muted draw_text.text_style: theme.font_body_s}
                                                    legend_relation_6 := ButtonFlatter{width: 44 height: 22 text: "Hide" draw_text +: {color: mod.tokens.text_link color_hover: mod.tokens.text_strong}}
                                                }
                                                legend_relation_row_7 := View{width: Fill height: 24 visible: false flow: Right spacing: 8 align: Align{y: 0.5}
                                                    legend_relation_name_7 := Label{width: Fill height: Fit max_lines: 1 text_overflow: Ellipsis text: "" draw_text.color: mod.tokens.text_secondary draw_text.text_style: theme.font_body_s}
                                                    legend_relation_count_7 := Label{width: Fit height: Fit text: "" draw_text.color: mod.tokens.text_muted draw_text.text_style: theme.font_body_s}
                                                    legend_relation_7 := ButtonFlatter{width: 44 height: 22 text: "Hide" draw_text +: {color: mod.tokens.text_link color_hover: mod.tokens.text_strong}}
                                                }
                                                legend_relation_row_8 := View{width: Fill height: 24 visible: false flow: Right spacing: 8 align: Align{y: 0.5}
                                                    legend_relation_name_8 := Label{width: Fill height: Fit max_lines: 1 text_overflow: Ellipsis text: "" draw_text.color: mod.tokens.text_secondary draw_text.text_style: theme.font_body_s}
                                                    legend_relation_count_8 := Label{width: Fit height: Fit text: "" draw_text.color: mod.tokens.text_muted draw_text.text_style: theme.font_body_s}
                                                    legend_relation_8 := ButtonFlatter{width: 44 height: 22 text: "Hide" draw_text +: {color: mod.tokens.text_link color_hover: mod.tokens.text_strong}}
                                                }
                                                legend_relation_row_9 := View{width: Fill height: 24 visible: false flow: Right spacing: 8 align: Align{y: 0.5}
                                                    legend_relation_name_9 := Label{width: Fill height: Fit max_lines: 1 text_overflow: Ellipsis text: "" draw_text.color: mod.tokens.text_secondary draw_text.text_style: theme.font_body_s}
                                                    legend_relation_count_9 := Label{width: Fit height: Fit text: "" draw_text.color: mod.tokens.text_muted draw_text.text_style: theme.font_body_s}
                                                    legend_relation_9 := ButtonFlatter{width: 44 height: 22 text: "Hide" draw_text +: {color: mod.tokens.text_link color_hover: mod.tokens.text_strong}}
                                                }
                                                legend_relation_row_10 := View{width: Fill height: 24 visible: false flow: Right spacing: 8 align: Align{y: 0.5}
                                                    legend_relation_name_10 := Label{width: Fill height: Fit max_lines: 1 text_overflow: Ellipsis text: "" draw_text.color: mod.tokens.text_secondary draw_text.text_style: theme.font_body_s}
                                                    legend_relation_count_10 := Label{width: Fit height: Fit text: "" draw_text.color: mod.tokens.text_muted draw_text.text_style: theme.font_body_s}
                                                    legend_relation_10 := ButtonFlatter{width: 44 height: 22 text: "Hide" draw_text +: {color: mod.tokens.text_link color_hover: mod.tokens.text_strong}}
                                                }
                                                legend_relation_row_11 := View{width: Fill height: 24 visible: false flow: Right spacing: 8 align: Align{y: 0.5}
                                                    legend_relation_name_11 := Label{width: Fill height: Fit max_lines: 1 text_overflow: Ellipsis text: "" draw_text.color: mod.tokens.text_secondary draw_text.text_style: theme.font_body_s}
                                                    legend_relation_count_11 := Label{width: Fit height: Fit text: "" draw_text.color: mod.tokens.text_muted draw_text.text_style: theme.font_body_s}
                                                    legend_relation_11 := ButtonFlatter{width: 44 height: 22 text: "Hide" draw_text +: {color: mod.tokens.text_link color_hover: mod.tokens.text_strong}}
                                                }
                                                legend_relation_row_12 := View{width: Fill height: 24 visible: false flow: Right spacing: 8 align: Align{y: 0.5}
                                                    legend_relation_name_12 := Label{width: Fill height: Fit max_lines: 1 text_overflow: Ellipsis text: "" draw_text.color: mod.tokens.text_secondary draw_text.text_style: theme.font_body_s}
                                                    legend_relation_count_12 := Label{width: Fit height: Fit text: "" draw_text.color: mod.tokens.text_muted draw_text.text_style: theme.font_body_s}
                                                    legend_relation_12 := ButtonFlatter{width: 44 height: 22 text: "Hide" draw_text +: {color: mod.tokens.text_link color_hover: mod.tokens.text_strong}}
                                                }
                                                legend_relation_row_13 := View{width: Fill height: 24 visible: false flow: Right spacing: 8 align: Align{y: 0.5}
                                                    legend_relation_name_13 := Label{width: Fill height: Fit max_lines: 1 text_overflow: Ellipsis text: "" draw_text.color: mod.tokens.text_secondary draw_text.text_style: theme.font_body_s}
                                                    legend_relation_count_13 := Label{width: Fit height: Fit text: "" draw_text.color: mod.tokens.text_muted draw_text.text_style: theme.font_body_s}
                                                    legend_relation_13 := ButtonFlatter{width: 44 height: 22 text: "Hide" draw_text +: {color: mod.tokens.text_link color_hover: mod.tokens.text_strong}}
                                                }
                                                legend_relation_row_14 := View{width: Fill height: 24 visible: false flow: Right spacing: 8 align: Align{y: 0.5}
                                                    legend_relation_name_14 := Label{width: Fill height: Fit max_lines: 1 text_overflow: Ellipsis text: "" draw_text.color: mod.tokens.text_secondary draw_text.text_style: theme.font_body_s}
                                                    legend_relation_count_14 := Label{width: Fit height: Fit text: "" draw_text.color: mod.tokens.text_muted draw_text.text_style: theme.font_body_s}
                                                    legend_relation_14 := ButtonFlatter{width: 44 height: 22 text: "Hide" draw_text +: {color: mod.tokens.text_link color_hover: mod.tokens.text_strong}}
                                                }
                                                legend_relation_row_15 := View{width: Fill height: 24 visible: false flow: Right spacing: 8 align: Align{y: 0.5}
                                                    legend_relation_name_15 := Label{width: Fill height: Fit max_lines: 1 text_overflow: Ellipsis text: "" draw_text.color: mod.tokens.text_secondary draw_text.text_style: theme.font_body_s}
                                                    legend_relation_count_15 := Label{width: Fit height: Fit text: "" draw_text.color: mod.tokens.text_muted draw_text.text_style: theme.font_body_s}
                                                    legend_relation_15 := ButtonFlatter{width: 44 height: 22 text: "Hide" draw_text +: {color: mod.tokens.text_link color_hover: mod.tokens.text_strong}}
                                                }
                                                legend_more := Label{width: Fill height: Fit visible: false text: "" draw_text.color: mod.tokens.text_muted draw_text.text_style: theme.font_body_s}
                                            }
                                            SolidView{width: Fill height: 1 draw_bg.color: mod.tokens.border_subtle}
                                            Label{text: "FIND" draw_text.color: mod.tokens.text_muted draw_text.text_style: theme.font_bold{font_size: theme.type_label_s_size}}
                                            explore_find := mod.widgets.FilterInput{width: Fill height: 30 empty_text: "Find a resource in the graph"}
                                            explore_find_count := Label{width: Fill height: Fit text: "" draw_text.color: mod.tokens.text_muted draw_text.text_style: theme.font_body_s}
                                        }
                                    }
                                    }
                                    map_gesture_footer := Label{
                                        width: Fill height: Fit visible: false
                                        max_lines: 1
                                        text: "Drag to pan · Scroll to zoom · Right-click for actions · Double-click to expand"
                                        draw_text.color: mod.tokens.text_muted
                                        draw_text.text_style: theme.font_body_s
                                    }
                                    graph_counts := Label{
                                        width: Fill height: Fit
                                        max_lines: 1
                                        text_overflow: Ellipsis
                                        text: ""
                                        draw_text.color: mod.tokens.text_muted
                                        draw_text.text_style: theme.font_body_s
                                    }
                                }
                            }

                            estate_pane := View{
                                width: Fill height: Fill
                                visible: false
                                flow: Down spacing: theme.space_1
                                padding: Inset{left: theme.space_6, right: theme.space_6, top: theme.space_1, bottom: theme.space_6}
                                estate_scope := Label{
                                    width: Fill height: Fit
                                    max_lines: 1
                                    text_overflow: Ellipsis
                                    text: "All services"
                                    draw_text.color: mod.tokens.text_secondary
                                    draw_text.text_style: theme.font_body_s
                                }
                                estate_chips := View{
                                    width: Fill height: Fit
                                    flow: Flow.Right{wrap: true} spacing: 10
                                    align: Align{y: 0.5}
                                    View{
                                        width: Fit height: 26 flow: Right spacing: 5 align: Align{y: 0.5}
                                        estate_swatch_0 := RoundedView{width: 8 height: 8 visible: false draw_bg.border_radius: 4}
                                        estate_service_0 := mod.widgets.FilterChip{width: Fit visible: false text: ""}
                                    }
                                    View{
                                        width: Fit height: 26 flow: Right spacing: 5 align: Align{y: 0.5}
                                        estate_swatch_1 := RoundedView{width: 8 height: 8 visible: false draw_bg.border_radius: 4}
                                        estate_service_1 := mod.widgets.FilterChip{width: Fit visible: false text: ""}
                                    }
                                    View{
                                        width: Fit height: 26 flow: Right spacing: 5 align: Align{y: 0.5}
                                        estate_swatch_2 := RoundedView{width: 8 height: 8 visible: false draw_bg.border_radius: 4}
                                        estate_service_2 := mod.widgets.FilterChip{width: Fit visible: false text: ""}
                                    }
                                    View{
                                        width: Fit height: 26 flow: Right spacing: 5 align: Align{y: 0.5}
                                        estate_swatch_3 := RoundedView{width: 8 height: 8 visible: false draw_bg.border_radius: 4}
                                        estate_service_3 := mod.widgets.FilterChip{width: Fit visible: false text: ""}
                                    }
                                    View{
                                        width: Fit height: 26 flow: Right spacing: 5 align: Align{y: 0.5}
                                        estate_swatch_4 := RoundedView{width: 8 height: 8 visible: false draw_bg.border_radius: 4}
                                        estate_service_4 := mod.widgets.FilterChip{width: Fit visible: false text: ""}
                                    }
                                    View{
                                        width: Fit height: 26 flow: Right spacing: 5 align: Align{y: 0.5}
                                        estate_swatch_5 := RoundedView{width: 8 height: 8 visible: false draw_bg.border_radius: 4}
                                        estate_service_5 := mod.widgets.FilterChip{width: Fit visible: false text: ""}
                                    }
                                    View{
                                        width: Fit height: 26 flow: Right spacing: 5 align: Align{y: 0.5}
                                        estate_swatch_6 := RoundedView{width: 8 height: 8 visible: false draw_bg.border_radius: 4}
                                        estate_service_6 := mod.widgets.FilterChip{width: Fit visible: false text: ""}
                                    }
                                    View{
                                        width: Fit height: 26 flow: Right spacing: 5 align: Align{y: 0.5}
                                        estate_swatch_7 := RoundedView{width: 8 height: 8 visible: false draw_bg.border_radius: 4}
                                        estate_service_7 := mod.widgets.FilterChip{width: Fit visible: false text: ""}
                                    }
                                    View{
                                        width: Fit height: 26 flow: Right spacing: 5 align: Align{y: 0.5}
                                        estate_swatch_8 := RoundedView{width: 8 height: 8 visible: false draw_bg.border_radius: 4}
                                        estate_service_8 := mod.widgets.FilterChip{width: Fit visible: false text: ""}
                                    }
                                    View{
                                        width: Fit height: 26 flow: Right spacing: 5 align: Align{y: 0.5}
                                        estate_swatch_9 := RoundedView{width: 8 height: 8 visible: false draw_bg.border_radius: 4}
                                        estate_service_9 := mod.widgets.FilterChip{width: Fit visible: false text: ""}
                                    }
                                    View{
                                        width: Fit height: 26 flow: Right spacing: 5 align: Align{y: 0.5}
                                        estate_swatch_10 := RoundedView{width: 8 height: 8 visible: false draw_bg.border_radius: 4}
                                        estate_service_10 := mod.widgets.FilterChip{width: Fit visible: false text: ""}
                                    }
                                    View{
                                        width: Fit height: 26 flow: Right spacing: 5 align: Align{y: 0.5}
                                        estate_swatch_11 := RoundedView{width: 8 height: 8 visible: false draw_bg.border_radius: 4}
                                        estate_service_11 := mod.widgets.FilterChip{width: Fit visible: false text: ""}
                                    }
                                    estate_service_prev := ButtonFlatter{width: Fit height: 26 visible: false text: "‹"}
                                    estate_service_page := Label{
                                        width: Fit height: Fit visible: false
                                        text: ""
                                        draw_text.color: mod.tokens.text_muted
                                        draw_text.text_style: theme.font_body_s
                                    }
                                    estate_service_next := ButtonFlatter{width: Fit height: 26 visible: false text: "›"}
                                }
                                View{
                                    width: Fill height: Fill new_batch: true
                                    estate_canvas := mod.widgets.EstateMap{width: Fill height: Fill}
                                }
                            }
                        }
                        b: View{
                        width: Fill height: Fill
                        inspector_rail := SolidView{
                            width: Fill height: Fill
                            flow: Down spacing: theme.space_2
                            padding: Inset{left: 22, right: 22, top: 26, bottom: 18}
                            draw_bg.color: mod.tokens.surface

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
                    overlays := mod.widgets.OverlayLayers{
                        menus := mod.widgets.MenuLayer{
                            draw_bg +: {color: mod.tokens.surface_raised border_color: mod.tokens.border_strong}
                            draw_row +: {color_hover: mod.tokens.surface_selected color_down: mod.tokens.surface_hover}
                            draw_label +: {color: mod.tokens.text_strong}
                            draw_section +: {color: mod.tokens.text_secondary}
                            draw_sep +: {color: mod.tokens.border_strong}
                        }
                        hover_tip := mod.widgets.CalloutTooltip{
                            text_color: mod.tokens.text_strong
                            bg_color: mod.tokens.surface_hover
                        }
                    }
                }
            }
        }
    }
}
