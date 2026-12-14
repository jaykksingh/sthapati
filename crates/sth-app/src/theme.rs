//! Colour tokens, type sizes and the egui style. Every colour used by the app
//! lives here under its design-token name; widgets never use raw hex values.

use eframe::egui::{
    self, Color32, CornerRadius, FontFamily, FontId, Margin, RichText, Stroke, TextStyle, Vec2,
};
use sth_model::RoomKind;

const fn hex(v: u32) -> Color32 {
    Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8)
}

pub const CANVAS: Color32 = hex(0xFAFAF7);
pub const GRID_MINOR: Color32 = hex(0xECEBE4);
pub const GRID_MAJOR: Color32 = hex(0xDAD8CE);
pub const CHROME: Color32 = hex(0xF2F1EC);
pub const PANEL: Color32 = hex(0xFFFFFF);
pub const BORDER: Color32 = hex(0xD9D7CE);
pub const FIELD_BORDER: Color32 = hex(0x878A90);
pub const INK: Color32 = hex(0x1F2328);
pub const INK_2: Color32 = hex(0x4B5563);
pub const ACCENT: Color32 = hex(0x2F6FEB);
pub const ACCENT_INK: Color32 = hex(0x1D4ED8);
pub const ACCENT_SOFT: Color32 = hex(0xE3ECFD);
pub const WALL: Color32 = hex(0x3A3F47);
pub const WALL_INTERNAL: Color32 = hex(0x6B7280);
pub const SNAP: Color32 = hex(0xC026D3);
pub const JOIN_OK: Color32 = hex(0x16A34A);
pub const OK_TEXT: Color32 = hex(0x166534);
pub const WARN: Color32 = hex(0xB45309);
pub const WARN_BG: Color32 = hex(0xFEF3C7);
pub const WARN_CHIP: Color32 = hex(0x92400E);
pub const ERROR: Color32 = hex(0xB91C1C);
pub const ERROR_BG: Color32 = hex(0xFEE2E2);
pub const DISABLED: Color32 = hex(0x9CA3AF);
pub const GHOST_LINE: Color32 = hex(0xA8A6A0);
/// 3D wall faces (light and shade) and roof tiles.
pub const WALL_FACE: Color32 = hex(0xE4E1D8);
pub const WALL_SHADE: Color32 = hex(0xC9C5BA);
pub const ROOF: Color32 = hex(0xA65A44);
pub const ROOF_SHADE: Color32 = hex(0x8A4836);
pub const GLASS: Color32 = hex(0x9DB8D9);
pub const GROUND: Color32 = hex(0xE9EDE2);

pub fn room_fill(kind: RoomKind) -> Color32 {
    match kind {
        RoomKind::Living => hex(0xE8F0FE),
        RoomKind::Kitchen => hex(0xFDF2E3),
        RoomKind::Bed => hex(0xEEF7EC),
        RoomKind::Bath => hex(0xE6F4F7),
        RoomKind::Hall | RoomKind::Stair => hex(0xF3F1F9),
        RoomKind::Study => hex(0xFBEFF3),
    }
}

/// Build-plan phases with their bar colour and the label colour on that bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Site,
    Structure,
    Envelope,
    Roof,
    Services,
    Finishes,
}

impl Phase {
    pub fn colour(self) -> Color32 {
        match self {
            Phase::Site => hex(0xA8A29E),
            Phase::Structure => hex(0x64748B),
            Phase::Envelope => hex(0x2F6FEB),
            Phase::Roof => hex(0x7C3AED),
            Phase::Services => hex(0x0EA5E9),
            Phase::Finishes => hex(0x16A34A),
        }
    }
    pub fn label_colour(self) -> Color32 {
        match self {
            Phase::Structure | Phase::Envelope | Phase::Roof => Color32::WHITE,
            _ => INK,
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Phase::Site => "Ground work",
            Phase::Structure => "Frame and walls",
            Phase::Envelope => "Windows, doors",
            Phase::Roof => "Roof",
            Phase::Services => "Wiring, plumbing",
            Phase::Finishes => "Finishing",
        }
    }
}

// Type sizes (px).
pub const SCREEN_TITLE: f32 = 20.0;
pub const PANEL_TITLE: f32 = 16.0;
pub const BODY: f32 = 14.0;
pub const SMALL: f32 = 13.0;
pub const NUMBERS: f32 = 13.0;

// Layout sizes (px).
pub const TITLE_BAR_H: f32 = 46.0;
pub const TABS_H: f32 = 40.0;
pub const TOOLBAR_W: f32 = 104.0;
pub const PALETTE_W: f32 = 104.0;
pub const INSPECTOR_W: f32 = 320.0;
pub const SUMMARY_H: f32 = 60.0;
pub const STATUS_H: f32 = 40.0;
pub const BUTTON_H: f32 = 40.0;

pub fn mono(size: f32) -> FontId {
    FontId::new(size, FontFamily::Monospace)
}

pub fn sans(size: f32) -> FontId {
    FontId::new(size, FontFamily::Proportional)
}

/// Plain word first, technical term after it in smaller secondary text.
pub fn term(ui: &mut egui::Ui, plain: &str, tech: &str) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        ui.label(RichText::new(plain).strong().color(INK));
        ui.label(RichText::new(tech).size(SMALL).color(INK_2));
    });
}

pub fn heading(ui: &mut egui::Ui, text: &str) {
    ui.label(RichText::new(text).size(SCREEN_TITLE).strong().color(INK));
}

pub fn panel_title(ui: &mut egui::Ui, text: &str) {
    ui.label(RichText::new(text).size(PANEL_TITLE).strong().color(INK));
}

pub fn secondary(text: impl Into<String>) -> RichText {
    RichText::new(text).color(INK_2)
}

pub fn num(text: impl Into<String>) -> RichText {
    RichText::new(text).font(mono(NUMBERS)).color(INK)
}

/// A primary button: accent fill, white label, 40 px high.
pub fn primary_button(ui: &mut egui::Ui, text: &str) -> egui::Response {
    ui.add(
        egui::Button::new(RichText::new(text).color(Color32::WHITE).strong())
            .fill(ACCENT)
            .corner_radius(CornerRadius::same(6))
            .min_size(Vec2::new(0.0, BUTTON_H)),
    )
}

/// A secondary button: white fill, field-border outline, 40 px high.
pub fn secondary_button(ui: &mut egui::Ui, text: &str) -> egui::Response {
    ui.add(
        egui::Button::new(RichText::new(text).color(INK).strong())
            .fill(PANEL)
            .stroke(Stroke::new(1.0, FIELD_BORDER))
            .corner_radius(CornerRadius::same(6))
            .min_size(Vec2::new(0.0, BUTTON_H)),
    )
}

/// A small rounded chip with a tone.
pub fn chip(ui: &mut egui::Ui, text: &str, fg: Color32, bg: Color32) -> egui::Response {
    egui::Frame::new()
        .fill(bg)
        .corner_radius(CornerRadius::same(4))
        .inner_margin(Margin::symmetric(8, 4))
        .show(ui, |ui| {
            ui.label(RichText::new(text).size(SMALL).strong().color(fg));
        })
        .response
}

/// A white card with a border and 8 px radius.
pub fn card() -> egui::Frame {
    egui::Frame::new()
        .fill(PANEL)
        .stroke(Stroke::new(1.0, BORDER))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::same(16))
}

/// A card of fixed width whose content stacks top to bottom, even in a row.
pub fn card_column(ui: &mut egui::Ui, width: f32, add: impl FnOnce(&mut egui::Ui)) {
    card().show(ui, |ui| {
        ui.set_width(width);
        ui.vertical(add);
    });
}

/// The engineer note: fixed on every structural screen, cannot be dismissed.
pub fn engineer_note(ui: &mut egui::Ui) {
    let resp = egui::Frame::new()
        .fill(WARN_BG)
        .corner_radius(CornerRadius::same(6))
        .inner_margin(Margin {
            left: 16,
            right: 12,
            top: 10,
            bottom: 10,
        })
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(
                RichText::new("Preliminary — get it checked and signed by a structural engineer")
                    .strong()
                    .color(WARN_CHIP),
            );
            ui.label(RichText::new(sth_engineering::PRELIMINARY_NOTE).color(INK));
        })
        .response;
    let r = resp.rect;
    ui.painter().rect_filled(
        egui::Rect::from_min_size(r.min, Vec2::new(4.0, r.height())),
        CornerRadius::ZERO,
        WARN,
    );
}

/// The same colour, darker by `f` (0..1), fully opaque.
pub fn shade(c: Color32, f: f32) -> Color32 {
    let m = |v: u8| (v as f32 * f).round().clamp(0.0, 255.0) as u8;
    Color32::from_rgb(m(c.r()), m(c.g()), m(c.b()))
}

/// Segmented control: returns true when the value changed.
pub fn segmented<T: PartialEq + Copy>(
    ui: &mut egui::Ui,
    value: &mut T,
    options: &[(T, &str)],
) -> bool {
    let mut changed = false;
    egui::Frame::new()
        .fill(GRID_MINOR)
        .stroke(Stroke::new(1.0, FIELD_BORDER))
        .corner_radius(CornerRadius::same(6))
        .inner_margin(Margin::same(2))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                for (v, label) in options {
                    let on = *value == *v;
                    let text = if on {
                        RichText::new(*label).strong().color(INK)
                    } else {
                        RichText::new(*label).color(INK_2)
                    };
                    let mut b = egui::Button::new(text)
                        .corner_radius(CornerRadius::same(5))
                        .min_size(Vec2::new(0.0, 30.0));
                    b = if on {
                        b.fill(PANEL).stroke(Stroke::new(1.5, ACCENT))
                    } else {
                        b.fill(Color32::TRANSPARENT).stroke(Stroke::NONE)
                    };
                    if ui.add(b).clicked() && !on {
                        *value = *v;
                        changed = true;
                    }
                }
            });
        });
    changed
}

/// Apply the light drafting-paper style.
pub fn apply(ctx: &egui::Context) {
    ctx.set_theme(egui::Theme::Light);
    ctx.all_styles_mut(|style| {
        style.text_styles = [
            (TextStyle::Heading, sans(SCREEN_TITLE)),
            (TextStyle::Body, sans(BODY)),
            (TextStyle::Button, sans(BODY)),
            (TextStyle::Monospace, mono(NUMBERS)),
            (TextStyle::Small, sans(SMALL)),
        ]
        .into();
        let s = &mut style.spacing;
        s.item_spacing = Vec2::new(8.0, 8.0);
        s.button_padding = Vec2::new(12.0, 6.0);
        s.interact_size = Vec2::new(40.0, 30.0);
        s.combo_width = 120.0;

        let v = &mut style.visuals;
        v.dark_mode = false;
        v.override_text_color = None;
        v.panel_fill = CHROME;
        v.window_fill = PANEL;
        v.window_stroke = Stroke::new(1.0, BORDER);
        v.extreme_bg_color = PANEL;
        v.faint_bg_color = CANVAS;
        v.hyperlink_color = ACCENT_INK;
        v.warn_fg_color = WARN;
        v.error_fg_color = ERROR;
        v.selection.bg_fill = ACCENT_SOFT;
        v.selection.stroke = Stroke::new(1.0, ACCENT_INK);
        v.window_corner_radius = CornerRadius::same(8);
        let w = &mut v.widgets;
        w.noninteractive.fg_stroke = Stroke::new(1.0, INK);
        w.noninteractive.bg_stroke = Stroke::new(1.0, BORDER);
        w.noninteractive.bg_fill = PANEL;
        w.inactive.fg_stroke = Stroke::new(1.0, INK);
        w.inactive.bg_fill = PANEL;
        w.inactive.weak_bg_fill = PANEL;
        w.inactive.bg_stroke = Stroke::new(1.0, FIELD_BORDER);
        w.inactive.corner_radius = CornerRadius::same(6);
        w.hovered.fg_stroke = Stroke::new(1.0, INK);
        w.hovered.bg_fill = ACCENT_SOFT;
        w.hovered.weak_bg_fill = ACCENT_SOFT;
        w.hovered.bg_stroke = Stroke::new(1.0, ACCENT);
        w.hovered.corner_radius = CornerRadius::same(6);
        w.active.fg_stroke = Stroke::new(1.0, INK);
        w.active.bg_fill = GRID_MAJOR;
        w.active.weak_bg_fill = GRID_MAJOR;
        w.active.bg_stroke = Stroke::new(2.0, ACCENT);
        w.active.corner_radius = CornerRadius::same(6);
        w.open = w.active;
    });
}
