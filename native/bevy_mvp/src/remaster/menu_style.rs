//! Desktop presentation only. Leave focus, selection and input routing to Egui.
use super::Page;
use bevy_egui::egui::{
    self, Align2, Color32, FontFamily, FontId, Rect, RichText, Stroke, pos2, vec2,
};

const PAPER: Color32 = Color32::from_rgb(255, 245, 226);
const GOLD: Color32 = Color32::from_rgb(255, 190, 91);
const ICE: Color32 = Color32::from_rgb(128, 218, 227);
const MUTED: Color32 = Color32::from_rgb(188, 199, 223);
const INK: Color32 = Color32::from_rgb(15, 19, 36);
const PANEL: Color32 = Color32::from_rgb(22, 28, 49);
const CELL: Color32 = Color32::from_rgb(37, 46, 72);
const HEADER: &str = "Barlow condensed";
const TITLE: &str = "Barlow black italic";

pub(super) fn theme(ctx: &egui::Context, scale: f32) {
    let mut fonts = egui::FontDefinitions::default();
    for (key, data) in [
        (
            "Barlow",
            &include_bytes!("../../art/type/Barlow-Medium.ttf")[..],
        ),
        (
            TITLE,
            &include_bytes!("../../art/type/BarlowCondensed-BlackItalic.ttf")[..],
        ),
        (
            HEADER,
            &include_bytes!("../../art/type/BarlowCondensed-SemiBold.ttf")[..],
        ),
    ] {
        fonts
            .font_data
            .insert(key.into(), egui::FontData::from_static(data).into());
        let family = if key == "Barlow" {
            FontFamily::Proportional
        } else {
            FontFamily::Name(key.into())
        };
        fonts
            .families
            .entry(family)
            .or_default()
            .insert(0, key.into());
    }
    ctx.set_fonts(fonts);
    ctx.set_zoom_factor(scale);
    let mut style = (*ctx.global_style()).clone();
    let mut v = egui::Visuals::dark();
    v.window_fill = INK;
    v.panel_fill = PANEL;
    v.extreme_bg_color = Color32::from_rgb(8, 13, 27);
    v.faint_bg_color = Color32::from_white_alpha(6);
    v.override_text_color = Some(PAPER);
    v.selection.bg_fill = Color32::from_rgb(50, 82, 99);
    v.selection.stroke = Stroke::new(1.5, ICE);
    v.widgets.noninteractive.bg_stroke = Stroke::new(1., Color32::from_white_alpha(28));
    v.widgets.noninteractive.fg_stroke = Stroke::new(1., MUTED);
    for (widget, bg, stroke) in [
        (&mut v.widgets.inactive, CELL, Stroke::NONE),
        (
            &mut v.widgets.hovered,
            Color32::from_rgb(52, 66, 96),
            Stroke::new(1.5, GOLD),
        ),
        (
            &mut v.widgets.active,
            Color32::from_rgb(60, 66, 91),
            Stroke::new(2., GOLD),
        ),
        (
            &mut v.widgets.open,
            Color32::from_rgb(41, 64, 84),
            Stroke::new(1., ICE),
        ),
    ] {
        widget.weak_bg_fill = bg;
        widget.bg_fill = bg;
        widget.bg_stroke = stroke;
        widget.fg_stroke = Stroke::new(1.5, PAPER);
        widget.corner_radius = 6.into();
        widget.expansion = 0.;
    }
    style.visuals = v;
    style.spacing.item_spacing = vec2(9., 5.);
    style.spacing.button_padding = vec2(10., 3.);
    style.spacing.interact_size.y = 24.;
    style.spacing.slider_width = 136.;
    for (text, size) in [
        (egui::TextStyle::Button, 15.5),
        (egui::TextStyle::Body, 15.),
        (egui::TextStyle::Small, 13.),
        (egui::TextStyle::Heading, 21.),
    ] {
        style.text_styles.insert(text, FontId::proportional(size));
    }
    ctx.set_global_style(style);
}

// Font changes become visible on the following pass. A fresh context can
// still paint and focus the first menu item immediately.
fn typeface(ctx: &egui::Context, name: &str, size: f32) -> FontId {
    let family = FontFamily::Name(name.into());
    if ctx.fonts(|f| f.definitions().families.contains_key(&family)) {
        FontId::new(size, family)
    } else {
        FontId::proportional(size * 0.8)
    }
}

fn stripes(painter: &egui::Painter, start: egui::Pos2, h: f32) {
    for i in 0..3 {
        let p = start + vec2(i as f32 * h * 0.56, 0.);
        painter.add(egui::Shape::convex_polygon(
            vec![
                p + vec2(0., h),
                p + vec2(h * 0.38, h),
                p + vec2(h * 0.76, 0.),
                p + vec2(h * 0.38, 0.),
            ],
            GOLD,
            Stroke::NONE,
        ));
    }
}

/// Preserve the view into the level to the right of the title. Smaller
/// windows need extra contrast behind the buttons across the entire width.
fn shade(ctx: &egui::Context, screen: Rect, side: bool, end: f32) {
    let painter = ctx.layer_painter(egui::LayerId::background());
    if !side {
        painter.rect_filled(screen, 0., Color32::from_rgba_unmultiplied(4, 7, 19, 165));
        return;
    }
    let mut mesh = egui::Mesh::default();
    let solid = screen.left() + end;
    for (i, (x, alpha)) in [
        (screen.left(), 252),
        (solid, 228),
        ((solid + 240.).min(screen.right()), 40),
        (screen.right(), 0),
    ]
    .into_iter()
    .enumerate()
    {
        let color = Color32::from_rgba_unmultiplied(8, 11, 27, alpha);
        mesh.colored_vertex(pos2(x, screen.top()), color);
        mesh.colored_vertex(pos2(x, screen.bottom()), color);
        if i > 0 {
            let k = i as u32 * 2;
            mesh.add_triangle(k - 2, k - 1, k);
            mesh.add_triangle(k, k - 1, k + 1);
        }
    }
    painter.add(egui::Shape::mesh(mesh));
}

pub(super) fn panel(ctx: &egui::Context, page: Page, home: bool) -> (egui::Window<'static>, f32) {
    let screen = ctx.content_rect();
    let side = home && screen.width() >= 660.;
    let gutter = (screen.width() * 0.05).clamp(24., 105.);
    let width = (screen.width() - 68.).clamp(236., if home { 348. } else { 836. });
    let height = (screen.height() - 34.).clamp(166., if home { 546. } else { 630. });
    shade(ctx, screen, side, width + gutter - 50.);
    let (anchor, frame) = if side {
        (Align2::LEFT_CENTER, egui::Frame::NONE)
    } else {
        (
            Align2::CENTER_CENTER,
            egui::Frame::window(&ctx.global_style())
                .inner_margin(18.)
                .corner_radius(18)
                .fill(INK)
                .stroke(Stroke::new(1., Color32::from_white_alpha(36))),
        )
    };
    let window = egui::Window::new("Fighting Force")
        .id(egui::Id::new(("remaster_menu", page as u8, home)))
        .title_bar(false)
        .collapsible(false)
        .resizable(false)
        .anchor(anchor, [if side { gutter } else { 0. }, 0.])
        .frame(frame)
        .fixed_size([width, height])
        .vscroll(true);
    (window, height)
}

pub(super) fn masthead(ui: &mut egui::Ui, home: bool, page: Page) {
    let height = if home { 88. } else { 31. };
    let (rect, _) =
        ui.allocate_exact_size(vec2(ui.available_width(), height), egui::Sense::hover());
    let painter = ui.painter();
    if home {
        let start = rect.left_top() + vec2(2., 3.);
        stripes(painter, start, 14.);
        painter.text(
            start + vec2(35., 6.),
            Align2::LEFT_CENTER,
            "A F T E R G L O W",
            typeface(ui.ctx(), HEADER, 15.),
            GOLD,
        );
        let size = (rect.width() * 0.165).min(58.);
        painter.text(
            rect.left_bottom(),
            Align2::LEFT_BOTTOM,
            "FIGHTING FORCE",
            typeface(ui.ctx(), TITLE, size),
            PAPER,
        );
        ui.add_space(11.);
    } else {
        stripes(painter, rect.left_top() + vec2(2., 6.), 14.);
        painter.text(
            rect.left_center() + vec2(36., -3.),
            Align2::LEFT_CENTER,
            "AFTERGLOW",
            typeface(ui.ctx(), TITLE, 24.),
            GOLD,
        );
        let name = match page {
            Page::Home => "GAME MENU",
            Page::Levels => "CAMPAIGN",
            Page::Local => "TWO PLAYERS",
            Page::Settings => "SETTINGS",
            Page::HighScores => "LEADERBOARD",
        };
        painter.text(
            rect.right_center() + vec2(-2., -2.),
            Align2::RIGHT_CENTER,
            name,
            typeface(ui.ctx(), HEADER, 16.),
            MUTED,
        );
        if rect.width() >= 577. && matches!(page, Page::Settings | Page::Levels) {
            painter.text(
                rect.center() + vec2(15., -2.),
                Align2::CENTER_CENTER,
                guide(page),
                FontId::proportional(13.),
                MUTED,
            );
        }
        ui.separator();
    }
}

/// Same control on title, pause and Graphics. Use actual buttons so Tab,
/// controller navigation and pointer activation all follow egui's focus.
pub(super) fn graphics_choice(
    ui: &mut egui::Ui,
    selected: Option<super::GraphicsStyle>,
) -> Option<super::GraphicsStyle> {
    use super::GraphicsStyle::*;
    let mut choice = None;
    let mut row = |ui: &mut egui::Ui| {
        let gap = ui.spacing().item_spacing.x;
        let width = ((ui.available_width() - gap) / 2.).clamp(82., 133.);
        for (style, label, tip) in [
            (Classic, "Classic", "Original PC textures and lighting."),
            (Afterglow, "Afterglow", "Cinematic lighting, reflections and optional new textures."),
        ] {
            let active = selected == Some(style);
            let text = RichText::new(label)
                .font(typeface(ui.ctx(), HEADER, 19.))
                .color(if active { INK } else { PAPER });
            let button = egui::Button::new(text)
                .min_size(vec2(width, 32.))
                .corner_radius(7)
                .selected(active);
            let button = if active { button.fill(GOLD) } else { button };
            let response = ui.add(button).on_hover_text(tip);
            if response.gained_focus() {
                response.scroll_to_me(None);
            }
            if response.clicked() && !active {
                choice = Some(style);
            }
        }
    };
    let title = if selected.is_some() { "GRAPHICS" } else { "CUSTOM" };
    let label = RichText::new(title).font(typeface(ui.ctx(), HEADER, 16.)).color(MUTED);
    if ui.available_width() < 267. {
        ui.label(label);
        ui.horizontal(row);
    } else {
        ui.horizontal(|ui| {
            ui.add_sized([66., 30.], egui::Label::new(label));
            row(ui);
        });
    }
    choice
}

pub(super) fn action(ui: &mut egui::Ui, label: &str, first: &mut bool) -> egui::Response {
    let size = vec2(ui.available_width().min(348.), 39.);
    let text = RichText::new(label).font(typeface(ui.ctx(), HEADER, 21.));
    let response = ui.add(egui::Button::new(text).min_size(size).corner_radius(22));
    if *first {
        response.request_focus();
        *first = false;
    }
    if response.gained_focus() {
        response.scroll_to_me(None);
    }
    let active = response.has_focus() || response.hovered();
    let amount = ui.ctx().animate_bool_with_time_and_easing(
        response.id.with("advance"),
        active,
        0.15,
        |t| 1. - (1. - t).powi(3),
    );
    if amount > 0. {
        let p = response.rect.right_center() - vec2(27. - 4. * amount, 0.);
        let tint = GOLD.gamma_multiply(amount);
        ui.painter().circle_filled(p, 11., tint);
        ui.painter()
            .line_segment([p + vec2(-2., -4.), p + vec2(2., 0.)], Stroke::new(2., INK));
        ui.painter()
            .line_segment([p + vec2(2., 0.), p + vec2(-2., 4.)], Stroke::new(2., INK));
    }
    response
}

fn guide(page: Page) -> &'static str {
    match page {
        Page::Settings => "LB / RB   Switch tabs       Enter / A   Select       Esc / B   Back",
        Page::Home => "Enter / A   Select       F2   Levels       F10   Settings",
        _ => "Tab / D-pad   Move        Enter / A   Select        Esc / B   Back",
    }
}

pub(super) fn help(ui: &mut egui::Ui, page: Page) {
    if matches!(page, Page::Settings | Page::Levels) && ui.available_width() >= 577. {
        return;
    }
    ui.add_space(3.);
    ui.separator();
    ui.label(RichText::new(guide(page)).color(MUTED).size(13.));
}

pub(super) fn credits(ui: &mut egui::Ui) {
    ui.collapsing("Type credits", |ui| {
        ui.label("Barlow and Barlow Condensed");
        ui.small(include_str!("../../art/type/OFL.txt"));
    });
}
