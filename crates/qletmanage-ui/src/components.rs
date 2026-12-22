use crate::theme::QletTheme;
use egui::{
    pos2, vec2, Color32, CornerRadius, Frame, Margin, Rect, RichText, Sense, Stroke, Ui, Vec2,
};
use qletmanage_core::NavSection;

pub fn draw_qlet_logo(ui: &mut Ui, theme: &QletTheme, size: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, CornerRadius::same(7), theme.accent);

    let center = rect.center();
    let r = size * 0.27;
    painter.circle_stroke(
        center,
        r,
        Stroke::new((size * 0.10).max(1.8), theme.button_text_on_accent),
    );
    let tail_start = center + Vec2::new(r * 0.35, r * 0.35);
    let tail_end = center + Vec2::new(r * 0.95, r * 0.95);
    painter.line_segment(
        [tail_start, tail_end],
        Stroke::new((size * 0.11).max(2.0), theme.button_text_on_accent),
    );
}

pub fn draw_nav_icon(ui: &mut Ui, section: NavSection, color: Color32, size: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    let p = ui.painter_at(rect);
    let stroke = Stroke::new(1.5_f32, color);
    let c = rect.center();
    let r = size * 0.36;

    match section {
        NavSection::Overview => {
            // House outline
            let top = pos2(c.x, c.y - r);
            let left = pos2(c.x - r, c.y - r * 0.1);
            let right = pos2(c.x + r, c.y - r * 0.1);
            let bl = pos2(c.x - r * 0.72, c.y + r * 0.9);
            let br = pos2(c.x + r * 0.72, c.y + r * 0.9);
            p.line_segment([left, top], stroke);
            p.line_segment([top, right], stroke);
            p.line_segment([pos2(c.x - r * 0.72, c.y), bl], stroke);
            p.line_segment([bl, br], stroke);
            p.line_segment([br, pos2(c.x + r * 0.72, c.y)], stroke);
        }
        NavSection::UploadCenter => {
            // Up arrow + tray
            p.line_segment(
                [pos2(c.x, c.y + r * 0.4), pos2(c.x, c.y - r * 0.85)],
                stroke,
            );
            p.line_segment(
                [
                    pos2(c.x, c.y - r * 0.85),
                    pos2(c.x - r * 0.45, c.y - r * 0.35),
                ],
                stroke,
            );
            p.line_segment(
                [
                    pos2(c.x, c.y - r * 0.85),
                    pos2(c.x + r * 0.45, c.y - r * 0.35),
                ],
                stroke,
            );
            p.line_segment(
                [
                    pos2(c.x - r * 0.85, c.y + r * 0.45),
                    pos2(c.x - r * 0.85, c.y + r * 0.85),
                ],
                stroke,
            );
            p.line_segment(
                [
                    pos2(c.x - r * 0.85, c.y + r * 0.85),
                    pos2(c.x + r * 0.85, c.y + r * 0.85),
                ],
                stroke,
            );
            p.line_segment(
                [
                    pos2(c.x + r * 0.85, c.y + r * 0.85),
                    pos2(c.x + r * 0.85, c.y + r * 0.45),
                ],
                stroke,
            );
        }
        NavSection::Repositories => {
            // Clean closed folder outline with tab
            let l = c.x - r * 0.85;
            let r_x = c.x + r * 0.85;
            let t = c.y - r * 0.65;
            let b = c.y + r * 0.72;
            let tab_r = c.x - r * 0.05;
            let step_y = c.y - r * 0.30;
            let pts = [
                pos2(l, t),
                pos2(tab_r, t),
                pos2(tab_r + r * 0.22, step_y),
                pos2(r_x, step_y),
                pos2(r_x, b),
                pos2(l, b),
            ];
            for w in pts.windows(2) {
                p.line_segment([w[0], w[1]], stroke);
            }
            p.line_segment([pts[5], pts[0]], stroke);
        }
        NavSection::GitChanges => {
            // Diff +/- lines
            p.line_segment(
                [
                    pos2(c.x - r * 0.7, c.y - r * 0.45),
                    pos2(c.x + r * 0.7, c.y - r * 0.45),
                ],
                stroke,
            );
            p.line_segment([pos2(c.x, c.y - r * 0.8), pos2(c.x, c.y - r * 0.1)], stroke);
            p.line_segment(
                [
                    pos2(c.x - r * 0.7, c.y + r * 0.45),
                    pos2(c.x + r * 0.7, c.y + r * 0.45),
                ],
                stroke,
            );
        }
        NavSection::BranchesHistory => {
            // Branch fork
            p.circle_stroke(pos2(c.x - r * 0.45, c.y - r * 0.55), r * 0.25, stroke);
            p.circle_stroke(pos2(c.x - r * 0.45, c.y + r * 0.55), r * 0.25, stroke);
            p.circle_stroke(pos2(c.x + r * 0.55, c.y - r * 0.1), r * 0.25, stroke);
            p.line_segment(
                [
                    pos2(c.x - r * 0.45, c.y - r * 0.3),
                    pos2(c.x - r * 0.45, c.y + r * 0.3),
                ],
                stroke,
            );
            p.line_segment(
                [
                    pos2(c.x - r * 0.45, c.y + r * 0.1),
                    pos2(c.x + r * 0.3, c.y - r * 0.1),
                ],
                stroke,
            );
        }
        NavSection::SecurityCenter => {
            // Shield
            let pts = [
                pos2(c.x, c.y - r * 0.9),
                pos2(c.x + r * 0.78, c.y - r * 0.5),
                pos2(c.x + r * 0.62, c.y + r * 0.35),
                pos2(c.x, c.y + r * 0.9),
                pos2(c.x - r * 0.62, c.y + r * 0.35),
                pos2(c.x - r * 0.78, c.y - r * 0.5),
            ];
            for w in pts.windows(2) {
                p.line_segment([w[0], w[1]], stroke);
            }
            p.line_segment([pts[5], pts[0]], stroke);
        }
        NavSection::ProjectAnalyzer => {
            // Magnifier + bars
            p.circle_stroke(c - vec2(r * 0.15, r * 0.15), r * 0.58, stroke);
            p.line_segment(
                [c + vec2(r * 0.28, r * 0.28), c + vec2(r * 0.85, r * 0.85)],
                stroke,
            );
        }
        NavSection::Activity => {
            // Pulse wave
            let pts = [
                pos2(c.x - r * 0.9, c.y),
                pos2(c.x - r * 0.4, c.y),
                pos2(c.x - r * 0.15, c.y - r * 0.7),
                pos2(c.x + r * 0.2, c.y + r * 0.7),
                pos2(c.x + r * 0.45, c.y),
                pos2(c.x + r * 0.9, c.y),
            ];
            for w in pts.windows(2) {
                p.line_segment([w[0], w[1]], stroke);
            }
        }
        NavSection::Automation => {
            // Lightning bolt
            let pts = [
                pos2(c.x + r * 0.15, c.y - r * 0.9),
                pos2(c.x - r * 0.55, c.y + r * 0.05),
                pos2(c.x + r * 0.05, c.y + r * 0.05),
                pos2(c.x - r * 0.15, c.y + r * 0.9),
                pos2(c.x + r * 0.55, c.y - r * 0.05),
                pos2(c.x - r * 0.05, c.y - r * 0.05),
            ];
            for w in pts.windows(2) {
                p.line_segment([w[0], w[1]], stroke);
            }
            p.line_segment([pts[5], pts[0]], stroke);
        }
        NavSection::Settings => {
            // Gear ring
            p.circle_stroke(c, r * 0.65, stroke);
            p.circle_stroke(c, r * 0.22, stroke);
        }
    }
}

pub fn styled_text_input(
    ui: &mut Ui,
    theme: &QletTheme,
    text: &mut String,
    hint: &str,
    password: bool,
    width: f32,
) -> egui::Response {
    let border = if theme.is_dark {
        Color32::from_rgb(0x4D, 0x45, 0x3D)
    } else {
        Color32::from_rgb(0xBF, 0xB6, 0xAA)
    };
    Frame::new()
        .fill(theme.surface_2)
        .stroke(Stroke::new(1.0_f32, border))
        .corner_radius(CornerRadius::same(7))
        .inner_margin(Margin::symmetric(10, 7))
        .show(ui, |ui| {
            ui.add(
                egui::TextEdit::singleline(text)
                    .frame(false)
                    .password(password)
                    .hint_text(RichText::new(hint).color(theme.text_muted))
                    .text_color(theme.text_primary)
                    .desired_width(width),
            )
        })
        .inner
}

pub fn card_title(ui: &mut Ui, theme: &QletTheme, title: &str) {
    ui.label(
        RichText::new(title)
            .size(15.0)
            .strong()
            .color(theme.text_primary),
    );
}

pub fn card_frame(theme: &QletTheme) -> Frame {
    Frame::new()
        .fill(theme.surface_1)
        .stroke(Stroke::new(1.0_f32, theme.border_subtle))
        .corner_radius(CornerRadius::same(12))
        .inner_margin(Margin::same(16))
}

pub fn elevated_frame(theme: &QletTheme) -> Frame {
    Frame::new()
        .fill(theme.surface_2)
        .stroke(Stroke::new(1.0_f32, theme.border_subtle))
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::same(12))
}

pub fn mini_stat_block(
    ui: &mut Ui,
    theme: &QletTheme,
    label: &str,
    value: &str,
    bar_fraction: f32,
    accent: Color32,
) {
    ui.vertical(|ui| {
        ui.label(RichText::new(label).size(12.0).color(theme.text_muted));
        ui.add_space(4.0);
        ui.label(
            RichText::new(value)
                .size(22.0)
                .strong()
                .monospace()
                .color(accent),
        );
        ui.add_space(6.0);
        let desired = vec2(ui.available_width().clamp(60.0, 120.0), 3.0);
        let (rect, _) = ui.allocate_exact_size(desired, Sense::hover());
        let p = ui.painter_at(rect);
        p.rect_filled(rect, CornerRadius::same(2), theme.border_subtle);
        let mut fill = rect;
        fill.set_width(rect.width() * bar_fraction.clamp(0.05, 1.0));
        p.rect_filled(fill, CornerRadius::same(2), accent);
    });
}

pub fn kv_row(ui: &mut Ui, theme: &QletTheme, key: &str, val: &str) {
    ui.horizontal(|ui| {
        ui.allocate_ui_with_layout(
            vec2(105.0, 18.0),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
                ui.label(RichText::new(key).size(12.5).color(theme.text_muted));
            },
        );
        ui.label(
            RichText::new(val)
                .size(12.5)
                .strong()
                .color(theme.text_primary),
        );
    });
}

pub fn status_chip(ui: &mut Ui, theme: &QletTheme, text: &str, color: Color32) {
    let fill = Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), 20);
    let border = lerp_color(color, theme.border_subtle, 0.45);
    Frame::new()
        .fill(fill)
        .stroke(Stroke::new(1.0_f32, border))
        .corner_radius(CornerRadius::same(6))
        .inner_margin(Margin::symmetric(8, 3))
        .show(ui, |ui| {
            ui.label(
                RichText::new(text)
                    .size(11.5)
                    .strong()
                    .color(theme.text_primary),
            );
        });
}

pub fn primary_button(ui: &mut Ui, theme: &QletTheme, label: &str) -> egui::Response {
    animated_button_impl(
        ui,
        theme,
        label,
        theme.accent,
        theme.accent_hover,
        theme.accent_hover,
        theme.button_text_on_accent,
    )
}

pub fn secondary_button(ui: &mut Ui, theme: &QletTheme, label: &str) -> egui::Response {
    animated_button_impl(
        ui,
        theme,
        label,
        theme.surface_2,
        theme.surface_hover,
        theme.border_subtle,
        theme.text_primary,
    )
}

pub fn styled_checkbox(
    ui: &mut Ui,
    theme: &QletTheme,
    checked: &mut bool,
    label: &str,
) -> egui::Response {
    ui.horizontal(|ui| {
        let id = ui.make_persistent_id(("qlet_chk", label)).with(ui.next_auto_id());
        let (box_rect, mut resp) = ui.allocate_exact_size(vec2(18.0, 18.0), Sense::click());
        if resp.clicked() {
            *checked = !*checked;
        }
        let check_t = ui.ctx().animate_bool_responsive(id.with("c"), *checked);
        let hover_t = ui.ctx().animate_bool_responsive(id.with("h"), resp.hovered());

        let fill = lerp_color(
            lerp_color(theme.surface_2, theme.surface_hover, hover_t),
            theme.accent,
            check_t,
        );
        let border = lerp_color(
            lerp_color(theme.border_subtle, theme.accent, hover_t * 0.6),
            theme.accent_hover,
            check_t,
        );

        let p = ui.painter_at(box_rect.expand(1.0));
        p.rect_filled(box_rect, CornerRadius::same(5), fill);
        p.rect_stroke(
            box_rect,
            CornerRadius::same(5),
            Stroke::new(1.0_f32, border),
            egui::StrokeKind::Inside,
        );
        if check_t > 0.1 {
            let c = box_rect.center();
            let s = Stroke::new(2.0_f32, theme.button_text_on_accent);
            p.line_segment([pos2(c.x - 4.2, c.y + 0.3), pos2(c.x - 1.2, c.y + 3.4)], s);
            p.line_segment([pos2(c.x - 1.2, c.y + 3.4), pos2(c.x + 4.4, c.y - 3.2)], s);
        }
        if resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
        if !label.is_empty() {
            let lbl_resp = ui.add(
                egui::Label::new(RichText::new(label).size(13.0).color(theme.text_primary))
                    .sense(Sense::click()),
            );
            if lbl_resp.clicked() {
                *checked = !*checked;
                resp.mark_changed();
            }
            if lbl_resp.hovered() {
                ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
            }
        }
        resp
    })
    .inner
}

pub fn link_action_button(
    ui: &mut Ui,
    theme: &QletTheme,
    label: &str,
    use_accent: bool,
) -> egui::Response {
    let base_col = if use_accent {
        theme.accent
    } else {
        theme.text_secondary
    };
    let font = egui::FontId::proportional(13.0);
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_string(), font, base_col);
    let desired = galley.size() + vec2(12.0, 8.0);
    let (rect, resp) = ui.allocate_exact_size(desired, Sense::click());

    let id = ui
        .make_persistent_id(("link_btn", label))
        .with(ui.next_auto_id());
    let hover_t = ui.ctx().animate_bool_responsive(id, resp.hovered());
    let p = ui.painter_at(rect);

    if hover_t > 0.01 {
        let bg = lerp_color(Color32::TRANSPARENT, theme.surface_hover, hover_t);
        p.rect_filled(rect, CornerRadius::same(6), bg);
    }
    let text_col = if resp.hovered() {
        if use_accent {
            theme.accent_hover
        } else {
            theme.text_primary
        }
    } else {
        base_col
    };
    p.galley(rect.center() - galley.size() * 0.5, galley, text_col);
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

pub fn danger_button(ui: &mut Ui, theme: &QletTheme, label: &str) -> egui::Response {
    let base =
        Color32::from_rgba_unmultiplied(theme.danger.r(), theme.danger.g(), theme.danger.b(), 36);
    let hover =
        Color32::from_rgba_unmultiplied(theme.danger.r(), theme.danger.g(), theme.danger.b(), 64);
    animated_button_impl(
        ui,
        theme,
        label,
        base,
        hover,
        theme.danger,
        theme.text_primary,
    )
}

fn animated_button_impl(
    ui: &mut Ui,
    theme: &QletTheme,
    label: &str,
    bg_idle: Color32,
    bg_hover: Color32,
    border: Color32,
    text_color: Color32,
) -> egui::Response {
    let id = ui.make_persistent_id(label).with(ui.next_auto_id());
    let font = egui::FontId::proportional(13.0);
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_string(), font, text_color);
    let desired = galley.size() + vec2(26.0, 14.0);
    let (rect, resp) = ui.allocate_exact_size(desired, Sense::click());

    let hover_t = ui
        .ctx()
        .animate_bool_responsive(id.with("hover"), resp.hovered());
    let press_t = ui
        .ctx()
        .animate_bool_responsive(id.with("press"), resp.is_pointer_button_down_on());

    let bg = lerp_color(bg_idle, bg_hover, hover_t);
    let hover_border = lerp_color(border, theme.accent, 0.55);
    let stroke_col = lerp_color(border, hover_border, hover_t);
    let draw_rect = rect.translate(vec2(0.0, press_t * 0.8));

    let painter = ui.painter_at(rect.expand(2.0));
    painter.rect_filled(draw_rect, CornerRadius::same(8), bg);
    painter.rect_stroke(
        draw_rect,
        CornerRadius::same(8),
        Stroke::new(1.0_f32, stroke_col),
        egui::StrokeKind::Inside,
    );
    painter.galley(draw_rect.center() - galley.size() * 0.5, galley, text_color);

    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

pub fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let inv = 1.0 - t;
    Color32::from_rgba_unmultiplied(
        (a.r() as f32 * inv + b.r() as f32 * t) as u8,
        (a.g() as f32 * inv + b.g() as f32 * t) as u8,
        (a.b() as f32 * inv + b.b() as f32 * t) as u8,
        (a.a() as f32 * inv + b.a() as f32 * t) as u8,
    )
}

pub fn progress_bar(ui: &mut Ui, theme: &QletTheme, fraction: f32, label: &str) {
    let clamped = fraction.clamp(0.0, 1.0);
    let desired = Vec2::new(ui.available_width().max(120.0), 16.0);
    let (rect, _) = ui.allocate_exact_size(desired, Sense::hover());
    let painter = ui.painter_at(rect);

    painter.rect_filled(rect, CornerRadius::same(5), theme.surface_2);
    painter.rect_stroke(
        rect,
        CornerRadius::same(5),
        Stroke::new(1.0_f32, theme.border_subtle),
        egui::StrokeKind::Inside,
    );

    if clamped > 0.0 {
        let mut fill_rect = rect;
        fill_rect.set_width((rect.width() * clamped).max(8.0));
        painter.rect_filled(fill_rect, CornerRadius::same(5), theme.accent);
    }

    if !label.is_empty() {
        painter.text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            label,
            egui::FontId::proportional(11.0),
            theme.text_primary,
        );
    }
}

pub fn draw_upload_illustration(
    ui: &mut Ui,
    theme: &QletTheme,
    size: f32,
    is_active: bool,
    reduced_motion: bool,
) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    let p = ui.painter_at(rect);
    let c = rect.center();
    let t = if is_active && !reduced_motion {
        ui.input(|i| i.time) as f32
    } else {
        0.0
    };

    // Subtle warm backdrop circle (never solid bright orange)
    let pulse = if is_active && !reduced_motion {
        0.85 + 0.15 * (t * 3.5).sin()
    } else {
        1.0
    };
    p.circle_filled(
        c,
        size * 0.45 * pulse,
        Color32::from_rgba_unmultiplied(theme.accent.r(), theme.accent.g(), theme.accent.b(), 24),
    );

    // Animated rotating orbital arc when unzipping or uploading
    if is_active && !reduced_motion {
        let r_arc = size * 0.43;
        let start_a = t * 3.2;
        let segs = 12;
        for s_idx in 0..segs {
            let a0 = start_a + (s_idx as f32 / segs as f32) * std::f32::consts::PI * 1.1;
            let a1 = start_a + ((s_idx + 1) as f32 / segs as f32) * std::f32::consts::PI * 1.1;
            p.line_segment(
                [
                    pos2(c.x + r_arc * a0.cos(), c.y + r_arc * a0.sin()),
                    pos2(c.x + r_arc * a1.cos(), c.y + r_arc * a1.sin()),
                ],
                Stroke::new(2.0_f32, theme.accent),
            );
        }
    }

    // Clean lower tray (U-shaped dock) so the upward arrow never collides with a top border
    let tray_w = size * 0.50;
    let tray_h = size * 0.22;
    let tray_b = c.y + size * 0.24;
    let tray_t = tray_b - tray_h;
    let tray_l = c.x - tray_w * 0.5;
    let tray_r = c.x + tray_w * 0.5;
    let tray_s = Stroke::new(2.2_f32, theme.text_primary);
    p.line_segment([pos2(tray_l, tray_t), pos2(tray_l, tray_b)], tray_s);
    p.line_segment([pos2(tray_l, tray_b), pos2(tray_r, tray_b)], tray_s);
    p.line_segment([pos2(tray_r, tray_b), pos2(tray_r, tray_t)], tray_s);

    // Floating upward arrow centered cleanly above the tray
    let bob = if is_active && !reduced_motion {
        -(t * 4.5).sin().abs() * (size * 0.07)
    } else {
        0.0
    };
    let arrow_s = Stroke::new(2.4_f32, theme.accent);
    let tip = pos2(c.x, c.y - size * 0.24 + bob);
    let base = pos2(c.x, c.y + size * 0.12 + bob);
    p.line_segment([base, tip], arrow_s);
    p.line_segment([tip, tip + vec2(-size * 0.13, size * 0.13)], arrow_s);
    p.line_segment([tip, tip + vec2(size * 0.13, size * 0.13)], arrow_s);

    // Subtle decorative corner nodes
    p.circle_filled(
        pos2(c.x + size * 0.26, c.y - size * 0.22),
        2.2,
        theme.accent,
    );
    p.circle_filled(
        pos2(c.x - size * 0.28, c.y - size * 0.10),
        1.6,
        theme.text_muted,
    );
}

pub fn draw_spinner_arc(ui: &mut Ui, theme: &QletTheme, size: f32, reduced_motion: bool) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    let p = ui.painter_at(rect);
    let c = rect.center();
    let r = size * 0.38;
    p.circle_stroke(c, r, Stroke::new(1.8_f32, theme.border_subtle));
    let t = if reduced_motion {
        0.0
    } else {
        ui.input(|i| i.time) as f32 * 4.2
    };
    let segs = 10;
    for idx in 0..segs {
        let a0 = t + (idx as f32 / segs as f32) * std::f32::consts::PI * 1.2;
        let a1 = t + ((idx + 1) as f32 / segs as f32) * std::f32::consts::PI * 1.2;
        p.line_segment(
            [
                pos2(c.x + r * a0.cos(), c.y + r * a0.sin()),
                pos2(c.x + r * a1.cos(), c.y + r * a1.sin()),
            ],
            Stroke::new(2.0_f32, theme.accent),
        );
    }
}

pub fn draw_activity_bar_chart(ui: &mut Ui, theme: &QletTheme, bars: &[(&str, f32)]) {
    let desired = vec2(ui.available_width().max(240.0), 86.0);
    let (rect, _) = ui.allocate_exact_size(desired, Sense::hover());
    let p = ui.painter_at(rect);

    let baseline_y = rect.bottom() - 20.0;
    p.line_segment(
        [
            pos2(rect.left(), baseline_y),
            pos2(rect.right(), baseline_y),
        ],
        Stroke::new(1.0_f32, theme.border_subtle),
    );

    if bars.is_empty() {
        return;
    }

    let count = bars.len() as f32;
    let slot_w = rect.width() / count;
    let bar_w = (slot_w * 0.58).clamp(10.0, 34.0);
    let max_h = (baseline_y - rect.top() - 8.0).max(16.0);

    for (idx, (label, norm)) in bars.iter().enumerate() {
        let cx = rect.left() + slot_w * (idx as f32 + 0.5);
        let h = (norm.clamp(0.06, 1.0)) * max_h;
        let bar_rect = Rect::from_min_max(
            pos2(cx - bar_w * 0.5, baseline_y - h),
            pos2(cx + bar_w * 0.5, baseline_y),
        );
        let col = if *norm <= 0.06 {
            theme.surface_2
        } else {
            theme.accent
        };
        p.rect_filled(bar_rect, CornerRadius::same(4), col);
        p.text(
            pos2(cx, rect.bottom() - 6.0),
            egui::Align2::CENTER_BOTTOM,
            label,
            egui::FontId::proportional(10.5),
            theme.text_muted,
        );
    }
}

pub fn draw_account_avatar(ui: &mut Ui, theme: &QletTheme, size: f32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    let p = ui.painter_at(rect);
    p.rect_filled(rect, CornerRadius::same(6), theme.surface_2);
    p.rect_stroke(
        rect,
        CornerRadius::same(6),
        Stroke::new(1.0_f32, theme.border_subtle),
        egui::StrokeKind::Inside,
    );
    let c = rect.center();
    let s = Stroke::new(1.4_f32, theme.text_secondary);
    p.circle_stroke(pos2(c.x, c.y - size * 0.13), size * 0.16, s);
    p.line_segment(
        [
            pos2(c.x - size * 0.24, c.y + size * 0.26),
            pos2(c.x + size * 0.24, c.y + size * 0.26),
        ],
        s,
    );
}

pub fn tab_button(ui: &mut Ui, theme: &QletTheme, label: &str, active: bool) -> egui::Response {
    let font = egui::FontId::proportional(13.5);
    let col = if active {
        theme.accent
    } else {
        theme.text_secondary
    };
    let galley = ui.painter().layout_no_wrap(label.to_string(), font, col);
    let desired = galley.size() + vec2(8.0, 10.0);
    let (rect, resp) = ui.allocate_exact_size(desired, Sense::click());
    let p = ui.painter_at(rect);

    let text_col = if active {
        theme.accent
    } else if resp.hovered() {
        theme.text_primary
    } else {
        theme.text_secondary
    };
    p.galley(pos2(rect.left() + 4.0, rect.top() + 2.0), galley, text_col);

    if active {
        p.line_segment(
            [
                pos2(rect.left() + 2.0, rect.bottom() - 2.0),
                pos2(rect.right() - 2.0, rect.bottom() - 2.0),
            ],
            Stroke::new(2.0_f32, theme.accent),
        );
    }
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

pub fn thin_health_bar(ui: &mut Ui, theme: &QletTheme, fraction: f32, color: Color32) {
    let clamped = fraction.clamp(0.0, 1.0);
    let desired = Vec2::new(ui.available_width().max(100.0), 7.0);
    let (rect, _) = ui.allocate_exact_size(desired, Sense::hover());
    let p = ui.painter_at(rect);
    p.rect_filled(rect, CornerRadius::same(4), theme.surface_2);
    if clamped > 0.0 {
        let mut fill = rect;
        fill.set_width((rect.width() * clamped).max(6.0));
        p.rect_filled(fill, CornerRadius::same(4), color);
    }
}

pub fn format_bytes(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = KB * 1024.0;
    const GB: f64 = MB * 1024.0;
    let b = bytes as f64;
    if b >= GB {
        format!("{:.2} GB", b / GB)
    } else if b >= MB {
        format!("{:.2} MB", b / MB)
    } else if b >= KB {
        format!("{:.1} KB", b / KB)
    } else {
        format!("{bytes} B")
    }
}
