use egui::{Color32, Vec2};

pub type Theme = ValorTheme;

#[derive(Debug, Clone)]
pub struct ValorTheme {
    pub bg_color: Color32,
    pub panel_bg: Color32,
    pub panel_border: Color32,
    pub accent_amber: Color32,
    pub accent_amber_light: Color32,
    pub accent_blue: Color32,
    pub accent_cyan: Color32,
    pub sidebar_bg: Color32,
    pub card_bg: Color32,
    pub text_primary: Color32,
    pub text_muted: Color32,
    pub danger: Color32,
    pub danger_soft: Color32,
    pub accent_soft: Color32,
    pub accent_coral: Color32,
    pub success: Color32,
    pub heat_0: Color32,
    pub heat_1: Color32,
    pub heat_2: Color32,
    pub heat_3: Color32,
    pub heat_4: Color32,
    pub name: String,

    pub corner_radius: f32,

    pub overlay_fill_rest: Color32,
    pub overlay_fill_hover: Color32,
    pub overlay_fill_pressed: Color32,

    pub overlay_border_rest_transport: Color32,
    pub overlay_border_rest_edge: Color32,
    pub overlay_border_rest_bar: Color32,
    pub overlay_border_hover: Color32,
    pub overlay_border_width: f32,

    pub overlay_transition_ms: f32,

    pub transport_button_size: Vec2,
    pub bottom_button_size: Vec2,
    pub edge_button_size: Vec2,

    pub overlay_icon_color: Color32,
    pub overlay_icon_color_hover: Color32,
    pub overlay_icon_stroke: f32,
    pub transport_icon_size: f32,
    pub transport_number_font_size: f32,
    pub bottom_icon_size: f32,
    pub edge_icon_size: f32,

    pub tooltip_fill: Color32,
    pub tooltip_border: Color32,
    pub tooltip_border_width: f32,
    pub tooltip_text_color: Color32,
    pub tooltip_font_size: f32,
    pub tooltip_padding: Vec2,
    pub tooltip_gap: f32,
    pub tooltip_shadow_color: Color32,
    pub tooltip_shadow_blur: f32,
    pub tooltip_shadow_offset_y: f32,

    pub bottom_bar_gradient_height: f32,
    pub bottom_bar_gradient_top: Color32,
    pub bottom_bar_gradient_bottom: Color32,
}

impl Default for ValorTheme {
    fn default() -> Self {
        Self::valor_dark()
    }
}

fn apply_overlay_defaults(mut theme: ValorTheme) -> ValorTheme {
    theme.corner_radius = 4.0;
    theme.overlay_fill_rest = Color32::TRANSPARENT;
    theme.overlay_fill_hover = Color32::from_rgba_unmultiplied(255, 255, 255, 31);
    theme.overlay_fill_pressed = Color32::from_rgba_unmultiplied(255, 255, 255, 56);
    theme.overlay_border_rest_transport = Color32::TRANSPARENT;
    theme.overlay_border_rest_edge = Color32::TRANSPARENT;
    theme.overlay_border_rest_bar = Color32::TRANSPARENT;
    theme.overlay_border_hover = Color32::TRANSPARENT;
    theme.overlay_border_width = 0.0;
    theme.overlay_transition_ms = 120.0;
    theme.transport_button_size = Vec2::new(40.0, 40.0);
    theme.bottom_button_size = Vec2::new(40.0, 40.0);
    theme.edge_button_size = Vec2::new(30.0, 100.0);
    theme.overlay_icon_color = Color32::WHITE;
    theme.overlay_icon_color_hover = Color32::WHITE;
    theme.overlay_icon_stroke = 1.5;
    theme.transport_icon_size = 24.0;
    theme.transport_number_font_size = 8.5;
    theme.bottom_icon_size = 20.0;
    theme.edge_icon_size = 22.0;
    theme.tooltip_fill = Color32::from_rgba_unmultiplied(32, 32, 32, 242);
    theme.tooltip_border = Color32::from_rgba_unmultiplied(255, 255, 255, 25);
    theme.tooltip_border_width = 1.0;
    theme.tooltip_text_color = Color32::WHITE;
    theme.tooltip_font_size = 12.0;
    theme.tooltip_padding = Vec2::new(10.0, 6.0);
    theme.tooltip_gap = 6.0;
    theme.tooltip_shadow_color = Color32::from_rgba_unmultiplied(0, 0, 0, 102);
    theme.tooltip_shadow_blur = 6.0;
    theme.tooltip_shadow_offset_y = 2.0;
    theme.bottom_bar_gradient_height = 160.0;
    theme.bottom_bar_gradient_top = Color32::TRANSPARENT;
    theme.bottom_bar_gradient_bottom = Color32::from_rgba_unmultiplied(0, 0, 0, 166);
    theme
}

impl ValorTheme {
    pub fn valor_dark() -> Self {
        apply_overlay_defaults(Self {
            bg_color: Color32::from_rgb(12, 14, 19),
            panel_bg: Color32::from_rgba_premultiplied(18, 18, 18, 245),
            panel_border: Color32::from_rgba_unmultiplied(255, 255, 255, 20),
            accent_amber: Color32::from_rgb(247, 177, 96),
            accent_amber_light: Color32::from_rgb(255, 255, 255),
            accent_blue: Color32::from_rgb(220, 220, 220),
            accent_cyan: Color32::from_rgb(180, 180, 180),
            sidebar_bg: Color32::from_rgb(14, 14, 14),
            card_bg: Color32::from_rgb(29, 33, 44),
            text_primary: Color32::from_rgb(243, 244, 246),
            text_muted: Color32::from_rgb(156, 163, 175),
            danger: Color32::from_rgb(190, 190, 190),
            danger_soft: Color32::from_rgba_unmultiplied(190, 190, 190, 36),
            accent_soft: Color32::from_rgba_unmultiplied(247, 177, 96, 28),
            accent_coral: Color32::from_rgb(205, 205, 205),
            success: Color32::from_rgb(220, 220, 220),
            heat_0: Color32::from_rgb(24, 24, 24),
            heat_1: Color32::from_rgb(64, 64, 64),
            heat_2: Color32::from_rgb(104, 104, 104),
            heat_3: Color32::from_rgb(154, 154, 154),
            heat_4: Color32::from_rgb(220, 220, 220),
            name: "Monochrome".to_string(),
            corner_radius: 0.0,
            overlay_fill_rest: Color32::TRANSPARENT,
            overlay_fill_hover: Color32::TRANSPARENT,
            overlay_fill_pressed: Color32::TRANSPARENT,
            overlay_border_rest_transport: Color32::TRANSPARENT,
            overlay_border_rest_edge: Color32::TRANSPARENT,
            overlay_border_rest_bar: Color32::TRANSPARENT,
            overlay_border_hover: Color32::TRANSPARENT,
            overlay_border_width: 1.0,
            overlay_transition_ms: 100.0,
            transport_button_size: Vec2::ZERO,
            bottom_button_size: Vec2::ZERO,
            edge_button_size: Vec2::ZERO,
            overlay_icon_color: Color32::WHITE,
            overlay_icon_color_hover: Color32::WHITE,
            overlay_icon_stroke: 1.5,
            transport_icon_size: 20.0,
            transport_number_font_size: 8.5,
            bottom_icon_size: 18.0,
            edge_icon_size: 22.0,
            tooltip_fill: Color32::TRANSPARENT,
            tooltip_border: Color32::TRANSPARENT,
            tooltip_border_width: 1.0,
            tooltip_text_color: Color32::WHITE,
            tooltip_font_size: 12.0,
            tooltip_padding: Vec2::ZERO,
            tooltip_gap: 6.0,
            tooltip_shadow_color: Color32::TRANSPARENT,
            tooltip_shadow_blur: 6.0,
            tooltip_shadow_offset_y: 2.0,
            bottom_bar_gradient_height: 160.0,
            bottom_bar_gradient_top: Color32::TRANSPARENT,
            bottom_bar_gradient_bottom: Color32::TRANSPARENT,
        })
    }
}
