//! The editor shell: title bar, menu row, ribbon, status bar and the panels floating over the viewport.

use bevy::ecs::error::Result as BevyResult;
use bevy::prelude::ResMut;
use bevy_egui::EguiContexts;
use bevy_egui::egui::{self, Align2, Color32, FontId, Frame, Margin, RichText, Sense, Stroke, Vec2};

use crate::anim::{self, hex, mix};
use crate::editor::{Editor, Status};
use crate::panels;
use crate::theme::{self, ACCENT, ACTIVE, BAR2, BORDER, BORDER_HI, FAINT, HOVER, LINE, OK, TEXT, WARN, bold, ic, mono};
use crate::view::{CameraRequest, RibbonTab, Stage, View};

/// An action requested by the shell, applied after drawing.
#[derive(Debug, Clone, Copy)]
enum Cmd {
    Undo,
    Redo,
    Save,
    Export,
    RandomSeed,
    Stage(Stage),
    Ribbon(RibbonTab),
    Camera(CameraRequest),
    Shadows,
    Night,
    Inspector,
    Deselect,
    ToggleSelectedHidden,
}

pub(crate) fn editor_ui(
    mut contexts: EguiContexts<'_, '_>,
    mut editor: ResMut<'_, Editor>,
    mut view: ResMut<'_, View>,
) -> BevyResult {
    let ctx = contexts.ctx_mut()?.clone();
    if !view.theme_installed {
        theme::install(&ctx);
        view.theme_installed = true;
        // The new fonts take effect on the next pass; drawing before that would hit unknown font families.
        ctx.request_repaint();
        return Ok(());
    }
    let dt = ctx.input(|input| input.stable_dt);
    if dt > 0.0 {
        view.fps = if view.fps <= 0.0 {
            1.0 / dt
        } else {
            view.fps * 0.92 + 0.08 / dt
        };
    }
    let mut commands = Vec::new();
    shortcuts(&ctx, &mut commands);

    let mut root = egui::Ui::new(
        ctx.clone(),
        "root".into(),
        egui::UiBuilder::new()
            .layer_id(egui::LayerId::background())
            .max_rect(ctx.viewport_rect()),
    );
    title_bar(&mut root, &editor);
    menu_and_ribbon(&mut root, &editor, &view, &mut commands);
    status_bar(&mut root, &view, &editor, &mut commands);
    let viewport = root.available_rect_before_wrap();
    view.viewport = viewport;

    if viewport.is_positive() {
        floating_panels(&ctx, viewport, &mut editor, &mut view);
        axis_gizmo(&ctx, viewport, &view, &mut commands);
        viewport_toolbar(&ctx, viewport, &view, &mut commands);
        toast(&ctx, viewport, &editor);
    }
    for command in commands {
        apply(command, &ctx, &mut editor, &mut view);
    }
    Ok(())
}

fn shortcuts(ctx: &egui::Context, commands: &mut Vec<Cmd>) {
    ctx.input(|input| {
        let command = input.modifiers.command;
        if command && input.modifiers.shift && input.key_pressed(egui::Key::Z)
            || command && input.key_pressed(egui::Key::Y)
        {
            commands.push(Cmd::Redo);
        } else if command && input.key_pressed(egui::Key::Z) {
            commands.push(Cmd::Undo);
        }
        if command && input.key_pressed(egui::Key::S) {
            commands.push(Cmd::Save);
        }
    });
    if !ctx.egui_wants_keyboard_input() {
        ctx.input(|input| {
            if input.key_pressed(egui::Key::F) {
                commands.push(Cmd::Camera(CameraRequest::Frame));
            }
            if input.key_pressed(egui::Key::N) {
                commands.push(Cmd::Inspector);
            }
            if input.key_pressed(egui::Key::Escape) {
                commands.push(Cmd::Deselect);
            }
        });
    }
}

fn apply(command: Cmd, ctx: &egui::Context, editor: &mut Editor, view: &mut View) {
    match command {
        Cmd::Undo => editor.undo(),
        Cmd::Redo => editor.redo(),
        Cmd::Save => editor.save(),
        Cmd::Export => {
            editor.export();
            view.export_started = Some(ctx.input(|input| input.time));
        }
        Cmd::RandomSeed => editor.randomize_seed(),
        Cmd::Stage(stage) => {
            view.stage = stage;
            view.inspector_open = true;
        }
        Cmd::Ribbon(tab) => view.ribbon = tab,
        Cmd::Camera(request) => view.camera_request = Some(request),
        Cmd::Shadows => view.shadows = !view.shadows,
        Cmd::Night => view.night = !view.night,
        Cmd::Inspector => view.inspector_open = !view.inspector_open,
        Cmd::Deselect => {
            editor.selected = None;
            editor.dirty = true;
        }
        Cmd::ToggleSelectedHidden => {
            if let Some(id) = editor.selected.clone() {
                let hidden = editor
                    .document
                    .tree()
                    .element(&id)
                    .is_some_and(|element| element.hidden);
                editor.set_hidden(&id, !hidden);
            }
        }
    }
}

// ---------------------------------------------------------------- title bar

/// Logo: a roofline with a smoke hole, as on the start screen.
fn logo(painter: &egui::Painter, rect: egui::Rect, colour: Color32, width: f32) {
    let points = [
        (0.0, 1.0),
        (0.2, 1.0),
        (0.3, 0.72),
        (0.4, 0.72),
        (0.5, 0.3),
        (0.6, 0.72),
        (0.7, 0.72),
        (0.8, 1.0),
        (1.0, 1.0),
    ];
    let points: Vec<egui::Pos2> = points
        .iter()
        .map(|(x, y)| egui::pos2(rect.left() + x * rect.width(), rect.top() + y * rect.height()))
        .collect();
    painter.add(egui::Shape::line(points, Stroke::new(width, colour)));
    for (x, y) in [(0.47, 0.62), (0.53, 0.62), (0.47, 0.78), (0.53, 0.78)] {
        let centre = egui::pos2(rect.left() + x * rect.width(), rect.top() + y * rect.height());
        painter.rect_filled(
            egui::Rect::from_center_size(centre, Vec2::splat(width * 1.1)),
            0,
            colour,
        );
    }
}

fn vsep(ui: &mut egui::Ui, height: f32) {
    let rect = ui.available_rect_before_wrap();
    ui.add_space(4.0);
    ui.painter().vline(
        ui.cursor().left(),
        rect.center().y - height / 2.0..=rect.center().y + height / 2.0,
        Stroke::new(1.0, BORDER),
    );
    ui.add_space(5.0);
}

/// Document tab: mode icon, name, dot when unsaved.
fn tab_chip(ui: &mut egui::Ui, name: &str, dirty: bool) {
    let font = FontId::proportional(13.0);
    let text_width = ui.fonts_mut(|fonts| fonts.layout_no_wrap(name.to_owned(), font.clone(), TEXT).size().x);
    let width = (10.0 + 14.0 + 7.0 + text_width + if dirty { 18.0 } else { 0.0 } + 14.0).clamp(96.0, 220.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 30.0), Sense::hover());
    let painter = ui.painter();
    painter.rect(
        rect,
        6,
        hex(0x2b_2b_2b),
        Stroke::new(1.0, BORDER_HI),
        egui::StrokeKind::Inside,
    );
    painter.text(
        rect.left_center() + Vec2::new(10.0, 0.0),
        Align2::LEFT_CENTER,
        ic::HOUSE,
        FontId::proportional(14.0),
        ACCENT,
    );
    painter.text(
        rect.left_center() + Vec2::new(31.0, 0.0),
        Align2::LEFT_CENTER,
        name,
        font,
        TEXT,
    );
    if dirty {
        painter.circle_filled(
            egui::pos2(rect.left() + 31.0 + text_width + 10.0, rect.center().y),
            3.5,
            hex(0xe0_e0_e0),
        );
    }
}

fn title_bar(root: &mut egui::Ui, editor: &Editor) {
    egui::Panel::top("title")
        .exact_size(40.0)
        .resizable(false)
        .frame(Frame::new().fill(BAR2).inner_margin(Margin {
            left: 10,
            right: 10,
            top: 0,
            bottom: 0,
        }))
        .show(root, |ui| {
            let full = ui.max_rect();
            ui.painter()
                .hline(full.x_range(), full.bottom(), Stroke::new(1.0, LINE));
            ui.horizontal_centered(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                let (logo_rect, _) = ui.allocate_exact_size(Vec2::new(32.0, 20.0), Sense::hover());
                logo(
                    ui.painter(),
                    logo_rect.shrink2(Vec2::new(1.0, 2.0)),
                    hex(0xf0_f0_f0),
                    2.0,
                );
                ui.add_space(2.0);
                ui.label(RichText::new("ProceduraSuite").family(bold()).size(14.0));
                ui.add_space(8.0);
                vsep(ui, 20.0);
                tab_chip(ui, "Chata zrębowa", !editor.document.edits().is_empty());
                theme::icon_btn(ui, ic::PLUS, false, "Nowy dokument — wkrótce");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        RichText::new(concat!("v", env!("CARGO_PKG_VERSION")))
                            .font(mono(12.0))
                            .color(hex(0xa8_a8_a8)),
                    );
                    ui.add_space(8.0);
                    search_button(ui);
                });
            });
        });
}

fn search_button(ui: &mut egui::Ui) {
    let (rect, response) = ui.allocate_exact_size(Vec2::new(30.0, 28.0), Sense::click());
    let hover = anim::ease(
        ui.ctx(),
        response.id.with("hov"),
        f32::from(u8::from(response.hovered())),
        anim::FAST,
    );
    let scaled = anim::scaled(rect, anim::press(ui.ctx(), &response));
    ui.painter().rect(
        scaled,
        6,
        mix(BAR2, HOVER, hover),
        Stroke::new(1.0, hex(0x5c_5c_5c)),
        egui::StrokeKind::Inside,
    );
    ui.painter().text(
        scaled.center(),
        Align2::CENTER_CENTER,
        ic::MAGNIFYING_GLASS,
        FontId::proportional(14.0),
        mix(hex(0xc4_c4_c4), TEXT, hover),
    );
    response.on_hover_text(
        "Skróty: Ctrl Z / Ctrl Y — cofnij / ponów · Ctrl S — zapisz · F — kadruj · N — inspektor · Esc — odznacz\n\
         Mysz: lewy przycisk — obrót, Shift + lewy — przesunięcie, kółko — przybliżenie",
    );
}

// ---------------------------------------------------------------- menu row and ribbon

struct RibbonButton {
    icon: &'static str,
    label: &'static str,
    on: bool,
    enabled: bool,
    cmd: Cmd,
}

#[expect(clippy::fn_params_excessive_bools, reason = "visual state flags of one button")]
const fn button(icon: &'static str, label: &'static str, on: bool, enabled: bool, cmd: Cmd) -> RibbonButton {
    RibbonButton {
        icon,
        label,
        on,
        enabled,
        cmd,
    }
}

fn ribbon_def(tab: RibbonTab, editor: &Editor, view: &View) -> Vec<(&'static str, Vec<RibbonButton>)> {
    let has_selection = editor.selected.is_some();
    match tab {
        RibbonTab::Generate => vec![
            (
                "Etapy",
                vec![
                    button(
                        ic::BOUNDING_BOX,
                        "Obrys",
                        view.stage == Stage::Outline,
                        true,
                        Cmd::Stage(Stage::Outline),
                    ),
                    button(
                        ic::WALL,
                        "Ściany",
                        view.stage == Stage::Walls,
                        true,
                        Cmd::Stage(Stage::Walls),
                    ),
                    button(
                        ic::DOOR,
                        "Otwory",
                        view.stage == Stage::Openings,
                        true,
                        Cmd::Stage(Stage::Openings),
                    ),
                    button(
                        ic::HOUSE_LINE,
                        "Dach",
                        view.stage == Stage::Roof,
                        true,
                        Cmd::Stage(Stage::Roof),
                    ),
                ],
            ),
            (
                "Wariant",
                vec![button(ic::DICE_FIVE, "Losuj ziarno", false, true, Cmd::RandomSeed)],
            ),
        ],
        RibbonTab::Edit => vec![
            (
                "Historia",
                vec![
                    button(
                        ic::ARROW_COUNTER_CLOCKWISE,
                        "Cofnij",
                        false,
                        editor.document.undo_label().is_some(),
                        Cmd::Undo,
                    ),
                    button(
                        ic::ARROW_CLOCKWISE,
                        "Ponów",
                        false,
                        editor.document.redo_label().is_some(),
                        Cmd::Redo,
                    ),
                ],
            ),
            (
                "Zaznaczenie",
                vec![
                    button(
                        ic::EYE_SLASH,
                        "Ukryj / pokaż",
                        false,
                        has_selection,
                        Cmd::ToggleSelectedHidden,
                    ),
                    button(ic::X, "Odznacz", false, has_selection, Cmd::Deselect),
                ],
            ),
        ],
        RibbonTab::View => vec![
            (
                "Kamera",
                vec![
                    button(
                        ic::CORNERS_OUT,
                        "Kadruj",
                        false,
                        true,
                        Cmd::Camera(CameraRequest::Frame),
                    ),
                    button(ic::SQUARE, "Z frontu", false, true, Cmd::Camera(CameraRequest::Front)),
                    button(ic::CUBE, "Izometria", false, true, Cmd::Camera(CameraRequest::Iso)),
                ],
            ),
            (
                "Światło",
                vec![
                    button(ic::SUN, "Cienie", view.shadows, true, Cmd::Shadows),
                    button(ic::CIRCLE_HALF, "Noc", view.night, true, Cmd::Night),
                ],
            ),
            (
                "Panele",
                vec![button(
                    ic::SIDEBAR_SIMPLE,
                    "Inspektor",
                    view.inspector_open,
                    true,
                    Cmd::Inspector,
                )],
            ),
        ],
        RibbonTab::Export => vec![(
            "Plik",
            vec![
                button(ic::FLOPPY_DISK, "Zapisz projekt", false, true, Cmd::Save),
                button(ic::DOWNLOAD_SIMPLE, "Eksport GLB", false, true, Cmd::Export),
            ],
        )],
    }
}

fn menu_and_ribbon(root: &mut egui::Ui, editor: &Editor, view: &View, commands: &mut Vec<Cmd>) {
    egui::Panel::top("menu")
        .exact_size(34.0)
        .resizable(false)
        .frame(Frame::new().fill(BAR2).inner_margin(Margin::symmetric(8, 0)))
        .show(root, |ui| {
            ui.horizontal_centered(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                if theme::icon_btn(ui, ic::FLOPPY_DISK, false, "Zapisz projekt (Ctrl S)").clicked() {
                    commands.push(Cmd::Save);
                }
                let undo = editor.document.undo_label();
                if theme::icon_btn(
                    ui,
                    ic::ARROW_COUNTER_CLOCKWISE,
                    false,
                    &format!("Cofnij (Ctrl Z){}", suffix(undo)),
                )
                .clicked()
                {
                    commands.push(Cmd::Undo);
                }
                let redo = editor.document.redo_label();
                if theme::icon_btn(
                    ui,
                    ic::ARROW_CLOCKWISE,
                    false,
                    &format!("Ponów (Ctrl Y){}", suffix(redo)),
                )
                .clicked()
                {
                    commands.push(Cmd::Redo);
                }
                vsep(ui, 18.0);
                for tab in RibbonTab::ALL {
                    ribbon_tab(ui, tab, view.ribbon == tab, commands);
                }
            });
        });
    egui::Panel::top("ribbon")
        .exact_size(76.0)
        .resizable(false)
        .frame(Frame::new().fill(BAR2).inner_margin(Margin {
            left: 6,
            right: 10,
            top: 0,
            bottom: 0,
        }))
        .show(root, |ui| {
            let full = ui.max_rect();
            ui.painter()
                .hline(full.x_range(), full.bottom(), Stroke::new(1.0, LINE));
            ui.horizontal_centered(|ui| {
                let fade = anim::appear(ui.ctx(), egui::Id::new(("ribbon-fade", view.ribbon)), anim::FAST);
                ui.scope(|ui| {
                    ui.set_opacity(fade);
                    for (group, buttons) in ribbon_def(view.ribbon, editor, view) {
                        theme::ribbon_group(ui, group, |ui| {
                            for item in buttons {
                                if theme::ribbon_btn(ui, item.icon, item.label, item.on, item.enabled).clicked() {
                                    commands.push(item.cmd);
                                }
                            }
                        });
                    }
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    export_button(ui, view, commands);
                });
            });
        });
}

fn suffix(label: Option<&str>) -> String {
    label.map_or_else(String::new, |label| format!(" · {label}"))
}

fn ribbon_tab(ui: &mut egui::Ui, tab: RibbonTab, on: bool, commands: &mut Vec<Cmd>) {
    let label = tab.label();
    let font = FontId::proportional(14.0);
    let width = ui.fonts_mut(|fonts| fonts.layout_no_wrap(label.to_owned(), font.clone(), TEXT).size().x) + 20.0;
    let (rect, response) = ui.allocate_exact_size(Vec2::new(width, 26.0), Sense::click());
    let ctx = ui.ctx().clone();
    let active = anim::ease(&ctx, response.id.with("on"), f32::from(u8::from(on)), anim::FAST);
    let hover = anim::ease(
        &ctx,
        response.id.with("hov"),
        f32::from(u8::from(response.hovered())),
        anim::FAST,
    );
    let scaled = anim::scaled(rect, anim::press(&ctx, &response));
    ui.painter()
        .rect_filled(scaled, 6, mix(mix(BAR2, hex(0x26_26_26), hover), ACTIVE, active));
    ui.painter().text(
        scaled.center(),
        Align2::CENTER_CENTER,
        label,
        font,
        mix(hex(0xc8_c8_c8), TEXT, active),
    );
    if response.clicked() {
        commands.push(Cmd::Ribbon(tab));
    }
}

/// Export button: progress fill, spinner while running, then a tick.
fn export_button(ui: &mut egui::Ui, view: &View, commands: &mut Vec<Cmd>) {
    let now = ui.input(|input| input.time);
    let elapsed = view.export_started.map(|start| {
        #[expect(clippy::cast_possible_truncation, reason = "a few seconds at most")]
        let seconds = (now - start) as f32;
        seconds
    });
    let (progress, running, done) = match elapsed {
        Some(e) if e < anim::MED => (e / anim::MED, true, false),
        Some(e) if e < anim::MED + 1.2 => (1.0, false, true),
        _ => (0.0, false, false),
    };
    if running || done {
        ui.ctx().request_repaint();
    }
    let (rect, response) = ui.allocate_exact_size(Vec2::new(168.0, 36.0), Sense::click());
    let hover = anim::ease(
        ui.ctx(),
        response.id.with("hov"),
        f32::from(u8::from(response.hovered())),
        anim::FAST,
    );
    let scaled = anim::scaled(rect, anim::press(ui.ctx(), &response));
    let painter = ui.painter();
    painter.rect(
        scaled,
        6,
        mix(hex(0x22_22_22), HOVER, hover),
        Stroke::new(1.0, if done { OK } else { hex(0x6b_6b_6b) }),
        egui::StrokeKind::Inside,
    );
    if progress > 0.0 && !done {
        let fill = egui::Rect::from_min_size(
            scaled.min,
            Vec2::new(scaled.width() * anim::ease_out(progress), scaled.height()),
        );
        painter.rect_filled(fill, 6, ACCENT.gamma_multiply(0.25));
    }
    let (label, colour) = if running {
        ("Eksport…", TEXT)
    } else if done {
        ("Zapisano", OK)
    } else {
        ("Eksport GLB", TEXT)
    };
    let galley = painter.layout_no_wrap(label.into(), FontId::new(14.0, bold()), colour);
    let x0 = scaled.center().x - f32::midpoint(galley.size().x, 24.0);
    let icon_centre = egui::pos2(x0 + 8.0, scaled.center().y);
    if running {
        anim::spinner(painter, icon_centre, 6.5, colour, 2.0);
    } else {
        painter.text(
            icon_centre,
            Align2::CENTER_CENTER,
            if done { ic::CHECK } else { ic::DOWNLOAD_SIMPLE },
            FontId::proportional(16.0),
            colour,
        );
    }
    painter.galley(
        egui::pos2(x0 + 24.0, scaled.center().y - galley.size().y / 2.0),
        galley,
        colour,
    );
    if response
        .on_hover_text("Zapis glTF do pliku chata.glb (profil Godot FPP)")
        .clicked()
        && !running
    {
        commands.push(Cmd::Export);
    }
}

// ---------------------------------------------------------------- status bar

/// Stage chip: ring while pending, filled tick when passed, highlighted when current.
fn step_chip(ui: &mut egui::Ui, label: &str, index: usize, current: usize) -> egui::Response {
    let font = FontId::proportional(13.0);
    let text_width = ui.fonts_mut(|fonts| fonts.layout_no_wrap(label.to_owned(), font.clone(), TEXT).size().x);
    let (rect, response) = ui.allocate_exact_size(Vec2::new(text_width + 41.0, 26.0), Sense::click());
    let ctx = ui.ctx().clone();
    let on = anim::ease(
        &ctx,
        response.id.with("on"),
        f32::from(u8::from(index == current)),
        anim::FAST,
    );
    let hover = anim::ease(
        &ctx,
        response.id.with("hov"),
        f32::from(u8::from(response.hovered())),
        anim::FAST,
    );
    let scaled = anim::scaled(rect, anim::press(&ctx, &response));
    let painter = ui.painter();
    painter.rect(
        scaled,
        5,
        mix(mix(BAR2, hex(0x24_24_24), hover), hex(0x26_26_26), on),
        Stroke::new(1.0, mix(BAR2, hex(0x3a_3a_3a), on)),
        egui::StrokeKind::Inside,
    );
    let centre = scaled.left_center() + Vec2::new(16.0, 0.0);
    if index < current {
        painter.circle_filled(centre, 6.0, ACCENT);
        painter.text(
            centre,
            Align2::CENTER_CENTER,
            ic::CHECK,
            FontId::proportional(8.5),
            hex(0x14_14_14),
        );
    } else {
        painter.circle_stroke(centre, 5.25, Stroke::new(1.5, mix(hex(0x6a_6a_6a), ACCENT, on)));
    }
    painter.text(
        scaled.left_center() + Vec2::new(29.0, 0.0),
        Align2::LEFT_CENTER,
        label,
        font,
        mix(hex(0xc8_c8_c8), TEXT, on.max(hover)),
    );
    response
}

fn thousands(value: usize) -> String {
    let digits = value.to_string();
    let mut grouped = String::new();
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            grouped.push('\u{a0}');
        }
        grouped.push(digit);
    }
    grouped
}

fn status_bar(root: &mut egui::Ui, view: &View, editor: &Editor, commands: &mut Vec<Cmd>) {
    egui::Panel::bottom("status")
        .exact_size(36.0)
        .resizable(false)
        .frame(Frame::new().fill(BAR2).inner_margin(Margin::symmetric(10, 0)))
        .show(root, |ui| {
            let full = ui.max_rect();
            ui.painter().hline(full.x_range(), full.top(), Stroke::new(1.0, LINE));
            ui.horizontal_centered(|ui| {
                ui.spacing_mut().item_spacing.x = 4.0;
                let status_width = 300.0;
                let left_width = (ui.available_width() - status_width).max(100.0);
                ui.allocate_ui_with_layout(
                    Vec2::new(left_width, full.height()),
                    egui::Layout::left_to_right(egui::Align::Center),
                    |ui| {
                        ui.label(RichText::new("Etapy").size(12.0).color(hex(0xa8_a8_a8)));
                        ui.add_space(2.0);
                        let current = Stage::ALL.iter().position(|stage| *stage == view.stage).unwrap_or(0);
                        for (index, stage) in Stage::ALL.into_iter().enumerate() {
                            if step_chip(ui, stage.label(), index, current).clicked() {
                                commands.push(Cmd::Stage(stage));
                            }
                        }
                    },
                );
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 16.0;
                    let colour = hex(0xa8_a8_a8);
                    ui.label(
                        RichText::new(format!("{} tri · {:.0} fps", thousands(view.triangles), view.fps))
                            .font(mono(12.0))
                            .color(colour),
                    );
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        let (dot, _) = ui.allocate_exact_size(Vec2::splat(6.0), Sense::hover());
                        ui.painter().circle_filled(dot.center(), 3.0, FAINT);
                        ui.label(RichText::new("MCP · wyłączony").size(12.0).color(colour))
                            .on_hover_text("Serwer MCP w aplikacji pojawi się w etapie M5; na razie działa `procedura mcp` w terminalu.");
                    });
                    ui.label(
                        RichText::new(format!("seed {}", editor.document.recipe().seed))
                            .font(mono(12.0))
                            .color(colour),
                    );
                });
            });
        });
}

// ---------------------------------------------------------------- floating panels

fn floating_panels(ctx: &egui::Context, viewport: egui::Rect, editor: &mut Editor, view: &mut View) {
    let left = egui::pos2(viewport.left() + 16.0, viewport.top() + 16.0);
    let browser_height = 340.0_f32.min(viewport.height() - 32.0);
    theme::floating(ctx, "browser", left, 290.0, |ui| {
        panels::browser(ui, editor, view, browser_height);
    });
    if view.inspector_open {
        let width = 330.0;
        let pos = egui::pos2(viewport.right() - 16.0 - width - 2.0, viewport.top() + 112.0);
        let max_height = (viewport.height() - 112.0 - 120.0).max(160.0);
        theme::inspector(ctx, view.stage.label(), pos, width, |ui| {
            panels::inspector(ui, editor, view, max_height);
        });
    }
}

/// World-axis gizmo (top right) and the "frame" button next to it.
fn axis_gizmo(ctx: &egui::Context, viewport: egui::Rect, view: &View, commands: &mut Vec<Cmd>) {
    let centre = egui::pos2(viewport.right() - 60.0, viewport.top() + 60.0);
    let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Middle, "gizmo".into()));
    painter.circle_filled(centre, 44.0, Color32::from_rgba_unmultiplied(0x18, 0x18, 0x18, 235));
    let inverse = view.camera_rotation.inverse();
    let mut axes = [
        (bevy::prelude::Vec3::X, "X", Color32::from_rgb(0xe0, 0x5a, 0x50)),
        (bevy::prelude::Vec3::Y, "Y", Color32::from_rgb(0x78, 0xc2, 0x5a)),
        (bevy::prelude::Vec3::Z, "Z", Color32::from_rgb(0x5a, 0x8a, 0xe8)),
    ]
    .map(|(axis, name, colour)| (inverse * axis, name, colour));
    axes.sort_by(|a, b| a.0.z.total_cmp(&b.0.z));
    for (vector, name, colour) in axes {
        let end = centre + Vec2::new(vector.x, -vector.y) * 30.0;
        painter.line_segment([centre, end], Stroke::new(2.0, colour));
        painter.circle_filled(end, 8.0, colour);
        painter.text(
            end,
            Align2::CENTER_CENTER,
            name,
            FontId::new(10.0, bold()),
            Color32::WHITE,
        );
    }
    egui::Area::new("home".into())
        .fixed_pos(egui::pos2(centre.x - 92.0, viewport.top() + 16.0))
        .order(egui::Order::Middle)
        .show(ctx, |ui| {
            Frame::new()
                .fill(Color32::from_rgb(0x18, 0x18, 0x18))
                .corner_radius(6)
                .show(ui, |ui| {
                    if theme::icon_btn(ui, ic::HOUSE, false, "Kadruj (F)").clicked() {
                        commands.push(Cmd::Camera(CameraRequest::Frame));
                    }
                });
        });
}

fn viewport_toolbar(ctx: &egui::Context, viewport: egui::Rect, view: &View, commands: &mut Vec<Cmd>) {
    egui::Area::new("vtoolbar".into())
        .pivot(Align2::CENTER_BOTTOM)
        .fixed_pos(egui::pos2(viewport.center().x, viewport.bottom() - 18.0))
        .order(egui::Order::Middle)
        .show(ctx, |ui| {
            theme::panel_frame()
                .inner_margin(Margin::symmetric(6, 5))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 4.0;
                        for (request, icon, tip) in [
                            (CameraRequest::Frame, ic::CORNERS_OUT, "Kadruj (F)"),
                            (CameraRequest::Front, ic::SQUARE, "Widok z frontu"),
                            (CameraRequest::Iso, ic::CUBE, "Izometria"),
                        ] {
                            if theme::icon_btn(ui, icon, false, tip).clicked() {
                                commands.push(Cmd::Camera(request));
                            }
                        }
                        theme::separator(ui);
                        if theme::icon_btn(ui, ic::CIRCLE_HALF, view.night, "Noc").clicked() {
                            commands.push(Cmd::Night);
                        }
                        if theme::icon_btn(ui, ic::SUN, view.shadows, "Cienie").clicked() {
                            commands.push(Cmd::Shadows);
                        }
                        if !view.inspector_open {
                            theme::separator(ui);
                            let label = egui::Button::new(RichText::new("Inspektor").size(13.0))
                                .fill(hex(0x24_24_24))
                                .stroke(Stroke::new(1.0, hex(0x6b_6b_6b)))
                                .min_size(Vec2::new(0.0, 30.0));
                            if ui.add(label).on_hover_text("Pokaż inspektor (N)").clicked() {
                                commands.push(Cmd::Inspector);
                            }
                        }
                        ui.add_space(4.0);
                    });
                });
        });
}

/// Toast at the bottom right of the view: slides up, stays 3 s, fades out.
fn toast(ctx: &egui::Context, viewport: egui::Rect, editor: &Editor) {
    let (message, error) = match &editor.status {
        Status::Idle => return,
        Status::Info(text) => (text.as_str(), false),
        Status::Error(text) => (text.as_str(), true),
    };
    let now = ctx.input(|input| input.time);
    let started = ctx.data_mut(|data| {
        let state = data.get_temp_mut_or_insert_with::<(String, f64)>(egui::Id::new("toast"), || (String::new(), now));
        if state.0 != message {
            *state = (message.to_owned(), now);
        }
        state.1
    });
    #[expect(clippy::cast_possible_truncation, reason = "a few seconds at most")]
    let elapsed = (now - started) as f32;
    let hold = 3.0;
    if elapsed > hold + anim::FAST {
        return;
    }
    ctx.request_repaint();
    let slide = anim::ease_out(anim::lerp_t(elapsed, 0.0, anim::MED));
    let fade = 1.0 - anim::lerp_t(elapsed, hold, hold + anim::FAST);
    egui::Area::new("toast".into())
        .pivot(Align2::RIGHT_BOTTOM)
        .fixed_pos(egui::pos2(
            viewport.right() - 18.0,
            viewport.bottom() - 70.0 + (1.0 - slide) * 12.0,
        ))
        .order(egui::Order::Foreground)
        .interactable(false)
        .show(ctx, |ui| {
            ui.set_opacity(slide.min(fade));
            Frame::new()
                .fill(BAR2)
                .stroke(Stroke::new(1.0, BORDER_HI))
                .corner_radius(8)
                .inner_margin(Margin::symmetric(16, 12))
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 10.0;
                        let (icon, colour) = if error { (ic::WARNING, WARN) } else { (ic::CHECK, OK) };
                        ui.label(RichText::new(icon).size(16.0).color(colour));
                        ui.label(RichText::new(message).size(13.5));
                    });
                });
        });
}

#[cfg(test)]
mod tests {
    use super::thousands;

    #[test]
    fn groups_thousands_with_no_break_spaces() {
        assert_eq!(thousands(0), "0");
        assert_eq!(thousands(999), "999");
        assert_eq!(thousands(12_345), "12\u{a0}345");
        assert_eq!(thousands(1_234_567), "1\u{a0}234\u{a0}567");
    }
}
