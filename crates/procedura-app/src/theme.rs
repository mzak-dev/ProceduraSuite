//! Dark theme shared with the Pierzeja editor: Lato + Cascadia Mono + Phosphor icons, colours,
//! floating-panel frames and the small widgets (number field with unit, ribbon button, toggle, pill).

use bevy_egui::egui::{self, Color32, CornerRadius, FontFamily, FontId, Frame, Margin, RichText, Sense, Stroke, Vec2};
pub(crate) use egui_phosphor::regular as ic;

use crate::anim::{self, hex, mix};

pub(crate) const PANEL: Color32 = Color32::from_rgb(0x1e, 0x1e, 0x1e);
pub(crate) const INPUT: Color32 = Color32::from_rgb(0x16, 0x16, 0x16);
pub(crate) const HOVER: Color32 = Color32::from_rgb(0x2a, 0x2a, 0x2a);
pub(crate) const ACTIVE: Color32 = Color32::from_rgb(0x30, 0x30, 0x30);
pub(crate) const BORDER: Color32 = Color32::from_rgb(0x2e, 0x2e, 0x2e);
pub(crate) const BORDER_HI: Color32 = Color32::from_rgb(0x44, 0x44, 0x44);
pub(crate) const TEXT: Color32 = Color32::from_rgb(0xe8, 0xe8, 0xe8);
pub(crate) const DIM: Color32 = Color32::from_rgb(0x9a, 0x9a, 0x9a);
pub(crate) const FAINT: Color32 = Color32::from_rgb(0x66, 0x66, 0x66);
pub(crate) const ACCENT: Color32 = Color32::from_rgb(0xe8, 0x73, 0x5a);
pub(crate) const ACCENT_DIM: Color32 = Color32::from_rgb(0x7a, 0x3b, 0x30);
pub(crate) const WARN: Color32 = Color32::from_rgb(0xe8, 0xc0, 0x5a);
/// Title, menu, ribbon and status bars.
pub(crate) const BAR2: Color32 = Color32::from_rgb(0x1b, 0x1b, 0x1b);
pub(crate) const LINE: Color32 = Color32::from_rgb(0x26, 0x26, 0x26);
pub(crate) const OK: Color32 = Color32::from_rgb(0x6c, 0xc2, 0x8a);

pub(crate) fn bold() -> FontFamily {
    FontFamily::Name("bold".into())
}

pub(crate) fn mono(size: f32) -> FontId {
    FontId::monospace(size)
}

/// Installs fonts, text styles and visuals. Call once at startup.
pub(crate) fn install(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    let font = |bytes: &'static [u8]| std::sync::Arc::new(egui::FontData::from_static(bytes));
    fonts.font_data.insert(
        "lato".into(),
        font(include_bytes!("../assets/fonts/LatoWeb-Regular.ttf")),
    );
    fonts.font_data.insert(
        "lato-semi".into(),
        font(include_bytes!("../assets/fonts/LatoWeb-Semibold.ttf")),
    );
    fonts.font_data.insert(
        "cascadia".into(),
        font(include_bytes!("../assets/fonts/CascadiaMono.ttf")),
    );
    if let Some(family) = fonts.families.get_mut(&FontFamily::Proportional) {
        family.insert(0, "lato".into());
    }
    if let Some(family) = fonts.families.get_mut(&FontFamily::Monospace) {
        family.insert(0, "cascadia".into());
    }
    let mut semibold = fonts
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();
    if let Some(first) = semibold.first_mut() {
        *first = "lato-semi".into();
    }
    fonts.families.insert(bold(), semibold);
    egui_phosphor::add_to_fonts(&mut fonts, egui_phosphor::Variant::Regular);
    for family in [FontFamily::Monospace, bold()] {
        if let Some(family) = fonts.families.get_mut(&family) {
            family.push("phosphor".into());
        }
    }
    ctx.set_fonts(fonts);

    ctx.set_theme(egui::Theme::Dark);
    ctx.all_styles_mut(|style| {
        use egui::TextStyle::{Body, Button, Heading, Monospace, Small};
        style.text_styles = [
            (Heading, FontId::new(15.0, bold())),
            (Body, FontId::proportional(13.5)),
            (Button, FontId::proportional(13.5)),
            (Small, FontId::proportional(11.5)),
            (Monospace, FontId::monospace(12.5)),
        ]
        .into();
        style.spacing.item_spacing = Vec2::new(8.0, 6.0);
        style.spacing.button_padding = Vec2::new(8.0, 4.0);
        style.spacing.interact_size.y = 26.0;
        style.interaction.selectable_labels = false;
        let visuals = &mut style.visuals;
        *visuals = egui::Visuals::dark();
        visuals.panel_fill = PANEL;
        visuals.window_fill = PANEL;
        visuals.window_stroke = Stroke::new(1.0, BORDER);
        visuals.window_corner_radius = CornerRadius::same(8);
        visuals.menu_corner_radius = CornerRadius::same(6);
        visuals.extreme_bg_color = INPUT;
        visuals.faint_bg_color = HOVER;
        visuals.override_text_color = Some(TEXT);
        visuals.selection.bg_fill = ACCENT_DIM;
        visuals.selection.stroke = Stroke::new(1.0, ACCENT);
        visuals.hyperlink_color = ACCENT;
        let widgets = &mut visuals.widgets;
        for (state, fill) in [
            (&mut widgets.noninteractive, PANEL),
            (&mut widgets.inactive, HOVER),
            (&mut widgets.hovered, ACTIVE),
            (&mut widgets.active, ACTIVE),
            (&mut widgets.open, ACTIVE),
        ] {
            state.bg_fill = fill;
            state.weak_bg_fill = fill;
            state.corner_radius = CornerRadius::same(6);
            state.fg_stroke.color = TEXT;
        }
        widgets.noninteractive.bg_stroke = Stroke::new(1.0, BORDER);
        widgets.noninteractive.fg_stroke.color = DIM;
        widgets.inactive.bg_stroke = Stroke::new(1.0, BORDER_HI);
        widgets.hovered.bg_stroke = Stroke::new(1.0, Color32::from_rgb(0x5a, 0x5a, 0x5a));
        widgets.active.bg_stroke = Stroke::new(1.0, ACCENT);
    });
}

/// Frame of a panel floating over the 3D view.
pub(crate) fn panel_frame() -> Frame {
    Frame::new()
        .fill(PANEL)
        .stroke(Stroke::new(1.0, BORDER))
        .corner_radius(8)
        .shadow(egui::epaint::Shadow {
            offset: [0, 4],
            blur: 16,
            spread: 0,
            color: Color32::from_black_alpha(90),
        })
}

/// Panel header: bold title, optional accent icon, and a right-aligned slot.
pub(crate) fn panel_header(ui: &mut egui::Ui, icon: Option<&str>, title: &str, right: impl FnOnce(&mut egui::Ui)) {
    Frame::new()
        .inner_margin(Margin {
            left: 12,
            right: 10,
            top: 9,
            bottom: 8,
        })
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                if let Some(icon) = icon {
                    ui.label(RichText::new(icon).color(ACCENT).size(15.0));
                }
                ui.label(RichText::new(title).family(bold()).size(14.0));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), right);
            });
        });
    hline(ui);
}

pub(crate) fn hline(ui: &mut egui::Ui) {
    let rect = ui.available_rect_before_wrap();
    ui.painter().hline(rect.x_range(), rect.top(), Stroke::new(1.0, BORDER));
    ui.add_space(1.0);
}

/// Panel at a fixed position over the viewport.
pub(crate) fn floating<R>(
    ctx: &egui::Context,
    id: &str,
    pos: egui::Pos2,
    width: f32,
    add: impl FnOnce(&mut egui::Ui) -> R,
) -> egui::InnerResponse<R> {
    egui::Area::new(egui::Id::new(id))
        .fixed_pos(pos)
        .order(egui::Order::Middle)
        .show(ctx, |ui| {
            panel_frame()
                .show(ui, |ui| {
                    ui.set_width(width);
                    add(ui)
                })
                .inner
        })
}

/// Inspector: slides in from the right when opened, content cross-fades when `key` changes.
pub(crate) fn inspector<R>(
    ctx: &egui::Context,
    key: impl std::hash::Hash + std::fmt::Debug,
    pos: egui::Pos2,
    width: f32,
    add: impl FnOnce(&mut egui::Ui) -> R,
) -> egui::InnerResponse<R> {
    let slide = anim::appear(ctx, egui::Id::new("insp-slide"), anim::MED);
    let opacity = anim::appear(ctx, egui::Id::new("insp-op"), anim::FAST);
    let content = anim::appear(ctx, egui::Id::new(("insp-item", key)), anim::FAST);
    let pos = pos + Vec2::new((1.0 - slide) * (width + 32.0), 0.0);
    egui::Area::new(egui::Id::new("inspector"))
        .fixed_pos(pos)
        .constrain(false)
        .order(egui::Order::Middle)
        .show(ctx, |ui| {
            ui.set_opacity(opacity);
            panel_frame()
                .show(ui, |ui| {
                    ui.set_width(width);
                    ui.set_opacity(opacity * content);
                    add(ui)
                })
                .inner
        })
}

/// Frameless icon button (title bar, viewport toolbar).
pub(crate) fn icon_btn(ui: &mut egui::Ui, icon: &str, on: bool, tip: &str) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(30.0), Sense::click());
    let ctx = ui.ctx();
    let hover = anim::ease(
        ctx,
        response.id.with("hov"),
        f32::from(u8::from(response.hovered())),
        anim::FAST,
    );
    let background = if on {
        ACTIVE
    } else {
        mix(Color32::TRANSPARENT, HOVER, hover)
    };
    let scaled = anim::scaled(rect, anim::press(ctx, &response));
    ui.painter().rect_filled(scaled, 6, background);
    let colour = if on { TEXT } else { mix(DIM, TEXT, hover) };
    ui.painter().text(
        scaled.center(),
        egui::Align2::CENTER_CENTER,
        icon,
        FontId::proportional(17.0 * scaled.width() / rect.width()),
        colour,
    );
    if tip.is_empty() {
        response
    } else {
        response.on_hover_text(tip)
    }
}

#[expect(clippy::fn_params_excessive_bools, reason = "visual state flags of one button")]
/// Large ribbon button: icon over a caption.
pub(crate) fn ribbon_btn(ui: &mut egui::Ui, icon: &str, label: &str, on: bool, enabled: bool) -> egui::Response {
    let font = FontId::proportional(12.0);
    let width =
        (ui.fonts_mut(|fonts| fonts.layout_no_wrap(label.into(), font.clone(), TEXT).size().x) + 16.0).max(60.0);
    let sense = if enabled { Sense::click() } else { Sense::hover() };
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, 52.0), sense);
    let ctx = ui.ctx();
    let hover = anim::ease(
        ctx,
        response.id.with("hov"),
        f32::from(u8::from(response.hovered() && enabled)),
        anim::FAST,
    );
    let active = anim::ease(ctx, response.id.with("on"), f32::from(u8::from(on)), anim::FAST);
    let scaled = anim::scaled(rect, anim::press(ctx, &response));
    let painter = ui.painter();
    painter.rect(
        scaled,
        6,
        mix(mix(Color32::TRANSPARENT, hex(0x26_26_26), hover), ACTIVE, active),
        Stroke::new(1.0, mix(Color32::TRANSPARENT, BORDER_HI, active)),
        egui::StrokeKind::Inside,
    );
    let colour = if enabled {
        mix(hex(0xd4_d4_d4), TEXT, hover.max(active))
    } else {
        FAINT
    };
    painter.text(
        scaled.center_top() + Vec2::new(0.0, 17.0),
        egui::Align2::CENTER_CENTER,
        icon,
        FontId::proportional(20.0),
        colour,
    );
    painter.text(
        scaled.center_bottom() - Vec2::new(0.0, 10.0),
        egui::Align2::CENTER_CENTER,
        label,
        font,
        colour,
    );
    response
}

/// Ribbon group: buttons in a row, a grey caption below and a vertical rule on the right.
pub(crate) fn ribbon_group(ui: &mut egui::Ui, label: &str, add: impl FnOnce(&mut egui::Ui)) {
    let caption_width = ui.fonts_mut(|fonts| {
        fonts
            .layout_no_wrap(label.to_owned(), FontId::proportional(11.0), DIM)
            .size()
            .x
    }) + 8.0;
    let response = ui.vertical(|ui| {
        ui.set_min_width(caption_width);
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 2.0;
            add(ui);
        });
        ui.add_space(-2.0);
        let width = ui.min_rect().width().max(caption_width);
        ui.allocate_ui_with_layout(
            Vec2::new(width, 16.0),
            egui::Layout::top_down(egui::Align::Center),
            |ui| {
                ui.add(egui::Label::new(RichText::new(label).size(11.0).color(hex(0xa0_a0_a0))).extend());
            },
        );
    });
    let x = response.response.rect.right() + 6.0;
    ui.painter().vline(
        x,
        response.response.rect.top() + 2.0..=response.response.rect.bottom() - 2.0,
        Stroke::new(1.0, BORDER),
    );
    ui.add_space(12.0);
}

/// Property row: dot when changed from the default, label, widget on the right.
pub(crate) fn prop_row<R>(
    ui: &mut egui::Ui,
    label: &str,
    modified: bool,
    hint: Option<&str>,
    add: impl FnOnce(&mut egui::Ui) -> R,
) -> R {
    ui.horizontal(|ui| {
        let (dot, _) = ui.allocate_exact_size(Vec2::new(8.0, 26.0), Sense::hover());
        if modified {
            ui.painter().circle_filled(dot.center(), 3.0, ACCENT);
        }
        let width = (ui.available_width() - 158.0).max(60.0);
        let caption = ui
            .allocate_ui_with_layout(
                Vec2::new(width, 26.0),
                egui::Layout::left_to_right(egui::Align::Center),
                |ui| {
                    ui.set_width(width);
                    ui.add(egui::Label::new(RichText::new(label).color(TEXT)).truncate())
                },
            )
            .inner;
        if let Some(hint) = hint.filter(|hint| !hint.is_empty()) {
            caption.on_hover_text(hint);
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), add)
            .inner
    })
    .inner
}

/// Number field: mono value on the left, unit on the right, accent border once modified.
pub(crate) fn num_field(
    ui: &mut egui::Ui,
    value: &mut f64,
    range: std::ops::RangeInclusive<f64>,
    step: f64,
    decimals: usize,
    unit: &str,
    modified: bool,
) -> egui::Response {
    let stroke = Stroke::new(1.0, if modified { ACCENT_DIM } else { BORDER_HI });
    let framed = Frame::new()
        .fill(INPUT)
        .stroke(stroke)
        .corner_radius(5)
        .inner_margin(Margin {
            left: 2,
            right: 8,
            top: 0,
            bottom: 0,
        })
        .show(ui, |ui| {
            ui.set_width(130.0);
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                ui.style_mut().override_font_id = Some(mono(12.5));
                let widgets = &mut ui.style_mut().visuals.widgets;
                for state in [&mut widgets.inactive, &mut widgets.hovered, &mut widgets.active] {
                    state.bg_fill = Color32::TRANSPARENT;
                    state.weak_bg_fill = Color32::TRANSPARENT;
                    state.bg_stroke = Stroke::NONE;
                }
                let speed = (step * 0.5).max((range.end() - range.start()) / 600.0);
                ui.add_space(6.0);
                let response = ui.add(
                    egui::DragValue::new(value)
                        .range(range)
                        .speed(speed)
                        .max_decimals(decimals)
                        .min_decimals(decimals),
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(RichText::new(unit).font(mono(11.0)).color(DIM));
                });
                response
            })
            .inner
        });
    let response = framed.inner;
    let alpha = anim::flash(
        ui.ctx(),
        response.id.with("flash"),
        response.changed() && !response.dragged(),
    );
    if alpha > 0.0 {
        ui.painter()
            .rect_filled(framed.response.rect, 5, ACCENT.gamma_multiply(alpha));
    }
    response
}

/// Thin vertical separator between toolbar groups.
pub(crate) fn separator(ui: &mut egui::Ui) {
    ui.add_space(4.0);
    let rect = ui.available_rect_before_wrap();
    ui.painter().vline(
        rect.left(),
        rect.top() + 4.0..=rect.top() + 26.0,
        Stroke::new(1.0, BORDER_HI),
    );
    ui.add_space(6.0);
}

/// Pill toggle with a sliding knob.
pub(crate) fn toggle(ui: &mut egui::Ui, on: &mut bool) -> egui::Response {
    let (rect, mut response) = ui.allocate_exact_size(Vec2::new(34.0, 20.0), Sense::click());
    if response.clicked() {
        *on = !*on;
        response.mark_changed();
    }
    let target = f32::from(u8::from(*on));
    let knob = anim::ease(ui.ctx(), response.id.with("knob"), target, anim::FAST);
    let track = mix(Color32::from_rgb(0x3a, 0x3a, 0x3a), ACCENT, knob);
    ui.painter().rect_filled(rect, 10, track);
    let x = egui::lerp(rect.left() + 10.0..=rect.right() - 10.0, knob);
    ui.painter()
        .circle_filled(egui::pos2(x, rect.center().y), 7.0, Color32::WHITE);
    response
}
