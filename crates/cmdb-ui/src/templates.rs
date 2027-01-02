use makepad_widgets::{ScriptMod, ScriptValue, ScriptVm};

makepad_widgets::script_mod! {
    use mod.prelude.widgets.*
    use mod.widgets.*

    mod.tokens = {
        bg: #071522
        surface: #0b1d2b
        surface_raised: #x122e3d
        surface_hover: #244150
        surface_selected: #245d69
        surface_muted: #56717d
        scrim: #0000008c
        transparent: #00000000
        border: #25414d
        border_strong: #315968
        border_subtle: #0b1d29
        border_hover: #9fc3cb
        text_strong: #ffffff
        text: #eaf5f5
        text_secondary: #c1d0dc
        text_muted: #a6b8c8
        text_subtle: #8ca4ad
        text_faint: #78919a
        text_link: #67d7c9
        text_bright: #d8e3e8
        accent: #55d9cb
        accent_strong: #71dcdb
        selection: #42d6c4
        warning: #e6c48f
        info: #9acaff
        success: #a4e3dc
        danger: #ff7a90
        hue_1: #55d9cb
        hue_2: #f0b429
        hue_3: #c792ea
        hue_4: #ff7a90
        hue_5: #7bd88f
        hue_6: #ffa261
        hue_7: #9aa7ff
        hue_neutral: #7d8696
    }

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
                let sheen = vec4(1.0) * (0.06 * self.hover * (1.0 - clamp(self.pos.y / 0.6, 0.0, 1.0)))
                let fill = sheen + base_fill * (1.0 - sheen.w)
                let border = Pal.premul(self.border_color)
                    .mix(Pal.premul(self.border_color_focus), self.focus)
                    .mix(Pal.premul(self.border_color_hover), self.hover)
                    .mix(Pal.premul(self.border_color_down), self.down)
                    .mix(Pal.premul(self.border_color_disabled), self.disabled)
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

    mod.widgets.ScreenHeader = View{
        width: Fill height: 36
        flow: Right spacing: 12
        align: Align{y: 0.5}
    }

    mod.widgets.ScreenTitle = Label{
        width: Fit height: Fit padding: 0
        draw_text.color: mod.tokens.text
        draw_text.text_style: theme.font_title_m
    }

    mod.widgets.Figure = RoundedView{
        width: Fill height: 84
        flow: Down spacing: 8
        align: Align{x: 0.0 y: 0.5}
        padding: Inset{left: 20 right: 20 top: 0 bottom: 0}
        draw_bg.color: mod.tokens.surface
        draw_bg.border_radius: 10.0
    }

    mod.widgets.FigureValue = Label{
        width: Fill height: Fit padding: 0 max_lines: 1
        text: "—"
        draw_text.color: mod.tokens.text
        draw_text.text_style: theme.font_bold{font_size: 19}
    }

    mod.widgets.Card = RoundedView{
        width: Fill height: Fit
        flow: Down spacing: 6
        padding: Inset{left: 20 right: 20 top: 18 bottom: 18}
        draw_bg.color: mod.tokens.surface
        draw_bg.border_radius: 10.0
    }

    mod.widgets.ColumnHead = Label{
        height: Fit
        draw_text.color: mod.tokens.text_muted
        draw_text.text_style: theme.font_bold{font_size: theme.type_label_s_size}
    }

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
            color: mod.tokens.transparent
            rotation_angle: instance(0.0)
            transform_svg_point: fn(pos: vec2) -> vec2 {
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
        height: Fit padding: 0
        draw_text.color: mod.tokens.text_muted
        draw_text.text_style: theme.font_bold{font_size: theme.type_label_s_size}
    }

    mod.widgets.FieldValue = Label{
        width: Fill height: Fit padding: 0
        max_lines: 1
        text_overflow: Ellipsis
        draw_text.color: theme.color_text
        draw_text.text_style: theme.font_code
    }

    mod.widgets.DetailLink = InventoryButton{
        width: Fill height: 22
        margin: 0 padding: 0 spacing: 0
        align: Align{x: 0.0 y: 0.5}
        label_align: Align{x: 0.0 y: 0.5}
        label_walk: Walk{width: Fill height: Fit}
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
        draw_icon +: {
            color: mod.tokens.text_secondary
            color_hover: mod.tokens.text_strong
            color_down: mod.tokens.text
        }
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

    mod.widgets.FilterChip = InventoryButton{
        width: Fill height: 26
        margin: 0 spacing: 0
        align: Align{x: 0.0 y: 0.5}
        label_walk: Walk{width: Fill height: Fit}
        label_align: Align{x: 0.0 y: 0.5}
        padding: Inset{left: 5 right: 5 top: 0 bottom: 0}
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
        width: Fill height: 32 margin: 0
        padding: Inset{left: 10 right: 10 top: 3 bottom: 0}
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

    mod.widgets.RefreshTab = mod.widgets.ViewTab{
        icon_walk: Walk{width: 12.0 height: 12.0 margin: Inset{right: 5}}
        draw_icon +: {
            svg: crate_resource("self:resources/icons/refresh.svg")
            color: mod.tokens.text_secondary
        }
    }

    let DetailAction = mod.widgets.InspectorAction{
        margin: 0 padding: Inset{left: 6 right: 6 top: 0 bottom: 0}
        spacing: 5
    }
    let DetailField = View{width: Fill height: Fit flow: Down spacing: 4}
    mod.widgets.DetailFields = View{
        width: Fill height: Fit
        flow: Down spacing: 15
        padding: Inset{top: 4}
        detail_name_block := View{
            width: Fill height: Fit cursor: MouseCursor.Default
            detail_name := Label{width: Fill height: Fit padding: 0 max_lines: 2 text_overflow: Ellipsis text: "" draw_text.color: theme.color_white draw_text.text_style: theme.font_title_s}
        }
        View{
            width: Fill height: Fit flow: Flow.Right{wrap: true} spacing: 8
            copy_resource_id := DetailAction{text: "Copy ID"}
            open_resource_graph := DetailAction{
                text: "Relationships"
                icon_walk: Walk{width: 12. height: 12.}
                draw_icon +: {svg: crate_resource("makepad_widgets:resources/icons/tab_tree.svg")}
            }
        }
        DetailField{
            mod.widgets.FieldKey{text: "ACCOUNT"}
            detail_account := mod.widgets.DetailLink{text: ""}
        }
        DetailField{
            mod.widgets.FieldKey{text: "REGION"}
            detail_region := mod.widgets.DetailLink{text: ""}
        }
        DetailField{
            mod.widgets.FieldKey{text: "TYPE"}
            detail_kind := mod.widgets.DetailLink{text: ""}
        }
        detail_id_block := DetailField{
            cursor: MouseCursor.Default
            mod.widgets.FieldKey{text: "ID"}
            detail_id := mod.widgets.FieldValue{text: "" max_lines: 2}
        }
        DetailField{
            mod.widgets.FieldKey{text: "FIRST SEEN"}
            detail_first_seen := mod.widgets.FieldValue{text: "" max_lines: 2}
        }
        DetailField{
            mod.widgets.FieldKey{text: "LAST CHANGED"}
            detail_last_changed := mod.widgets.FieldValue{text: "" max_lines: 3}
        }
        detail_technical_toggle := DetailAction{text: "Technical details"}
        detail_technical := View{
            width: Fill height: Fit visible: false
            flow: Down spacing: 15
            DetailField{
                mod.widgets.FieldKey{text: "RECORD SIZE"}
                detail_record := mod.widgets.FieldValue{text: ""}
            }
            detail_hash_block := DetailField{
                cursor: MouseCursor.Default
                mod.widgets.FieldKey{text: "CONTENT HASH"}
                detail_hash := mod.widgets.FieldValue{text: ""}
            }
        }
    }
}
