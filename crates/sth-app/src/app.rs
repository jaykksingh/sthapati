//! App state and the editor frame: title bar, mode tabs, toolbar or palette,
//! inspector, status bar and summary strip.

use std::collections::HashSet;

use eframe::egui::{
    self, Color32, CornerRadius, Margin, Pos2, RichText, Sense, Stroke, StrokeKind, Vec2,
};
use sth_engineering::GroupBy;
use sth_kernel::{JoinEvent, Plan};
use sth_model::{sample, Pt, RoomKind};

use crate::engine::{self, Engine};
use crate::house::{self, Edits, Fix, Issue};
use crate::icons::{self, Icon};
use crate::iso3d;
use crate::plan_painter::{Layers, View};
use crate::screens;
use crate::shots::Shots;
use crate::theme::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen {
    Start,
    Wizard,
    Layouts,
    Editor,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Plan,
    View3d,
    Structure,
    BuildPlan,
    Cost,
    Checks,
}

pub const TABS: [(Tab, &str); 6] = [
    (Tab::Plan, "Plan"),
    (Tab::View3d, "3D"),
    (Tab::Structure, "Structure"),
    (Tab::BuildPlan, "Build plan (4D)"),
    (Tab::Cost, "Cost (5D)"),
    (Tab::Checks, "Checks"),
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tool {
    Select,
    DrawWall,
}

/// The Simple toolbar button that is active on the Plan tab.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Focus {
    Rooms,
    Openings,
    Furniture,
    Stairs,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CostView {
    Estimate,
    Materials,
}

/// One floor's wall network in the kernel, with the ids the sample started with.
pub struct KernelFloor {
    pub plan: Plan,
    pub base: HashSet<u32>,
}

pub struct PlanState {
    pub floor: usize,
    pub view: Option<View>,
    pub layers: Layers,
    pub tool: Tool,
    pub focus: Focus,
    pub selected_room: Option<&'static str>,
    pub wall_start: Option<Pt>,
    pub hover: Option<Pt>,
    pub message: Option<(String, Color32)>,
    pub last_joins: Vec<JoinEvent>,
}

impl Default for PlanState {
    fn default() -> Self {
        Self {
            floor: 0,
            view: None,
            layers: Layers::default(),
            tool: Tool::Select,
            focus: Focus::Rooms,
            selected_room: None,
            wall_start: None,
            hover: None,
            message: None,
            last_joins: Vec::new(),
        }
    }
}

pub struct Wizard {
    pub step: usize,
    pub plot: usize,
    pub facing: usize,
    pub floors: usize,
    pub bhk: u32,
    pub baths: u32,
    pub pooja: u32,
    pub study: u32,
    pub parking: u32,
    pub budget_lakh: f64,
    pub style: usize,
}

impl Default for Wizard {
    fn default() -> Self {
        Self {
            step: 2,
            plot: 1,
            facing: 1,
            floors: 1,
            bhk: 3,
            baths: 2,
            pooja: 0,
            study: 1,
            parking: 0,
            budget_lakh: 28.0,
            style: 2,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Action {
    Kernel(usize),
    Fix(Fix),
}

pub struct App {
    pub screen: Screen,
    pub tab: Tab,
    pub advanced: bool,
    pub wizard: Wizard,
    pub plan: PlanState,
    kernel: [Option<KernelFloor>; 2],
    kernel_tried: [bool; 2],
    pub edits: Edits,
    pub issues: Vec<Issue>,
    undo: Vec<Action>,
    redo: Vec<Action>,
    pub engine: Engine,
    /// What-if structure for a different number of floors (Structure tab only).
    pub whatif: Engine,
    pub mat_group: GroupBy,
    pub cost_view: CostView,
    pub view3d: iso3d::Options,
    pub week: u32,
    pub show_help: bool,
    pub show_details: bool,
    pub selected_issue: usize,
    pub shots: Option<Shots>,
}

impl App {
    pub fn new(cc: &eframe::CreationContext<'_>, shots: Option<Shots>) -> Self {
        apply(&cc.egui_ctx);
        let mut app = Self {
            screen: Screen::Start,
            tab: Tab::Plan,
            advanced: false,
            wizard: Wizard::default(),
            plan: PlanState::default(),
            kernel: [None, None],
            kernel_tried: [false, false],
            edits: Edits::default(),
            issues: Vec::new(),
            undo: Vec::new(),
            redo: Vec::new(),
            engine: Engine::default(),
            whatif: Engine::default(),
            mat_group: GroupBy::Phase,
            cost_view: CostView::Estimate,
            view3d: iso3d::Options::default(),
            week: 8,
            show_help: false,
            show_details: false,
            selected_issue: 0,
            shots,
        };
        app.issues = house::find_issues(&app.edits);
        app
    }

    pub fn open_editor(&mut self, tab: Tab) {
        self.screen = Screen::Editor;
        self.tab = tab;
    }

    /// The kernel plan for a floor, built from the sample on first use.
    /// `None` when the wall engine is not available in this build.
    pub fn kernel(&mut self, floor: usize) -> Option<&mut KernelFloor> {
        if !self.kernel_tried[floor] {
            self.kernel_tried[floor] = true;
            let fl = house::floor(floor);
            self.kernel[floor] = engine::guard(|| {
                let plan = sth_kernel::plan_from_floor(&fl);
                let base = plan.walls().iter().map(|w| w.id).collect();
                KernelFloor { plan, base }
            });
        }
        self.kernel[floor].as_mut()
    }

    pub fn kernel_ready(&mut self) -> bool {
        let f = self.plan.floor;
        self.kernel(f).is_some()
    }

    /// Add a wall on the current floor through the kernel.
    pub fn add_wall(&mut self, a: Pt, b: Pt) {
        let f = self.plan.floor;
        let Some(k) = self.kernel(f) else {
            self.plan.message = Some((
                "Drawing walls needs the wall engine, which is not in this build yet.".into(),
                WARN,
            ));
            return;
        };
        match engine::guard(|| k.plan.add_wall(a, b, sample::T_INT)) {
            Some(res) => {
                let n = res.joins.len();
                self.plan.message = Some((
                    if n == 0 {
                        "Wall added. It does not touch another wall yet.".into()
                    } else {
                        format!(
                            "Wall added. Walls join by themselves: {n} join{}.",
                            if n == 1 { "" } else { "s" }
                        )
                    },
                    OK_TEXT,
                ));
                self.plan.last_joins = res.joins;
                self.push(Action::Kernel(f));
            }
            None => {
                self.plan.message =
                    Some(("The wall engine could not add this wall.".into(), ERROR));
            }
        }
    }

    pub fn apply_fix(&mut self, fix: Fix) {
        self.edits.apply(fix);
        self.push(Action::Fix(fix));
        self.issues = house::find_issues(&self.edits);
    }

    fn push(&mut self, a: Action) {
        self.undo.push(a);
        self.redo.clear();
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    pub fn undo(&mut self) {
        let Some(a) = self.undo.pop() else { return };
        match a {
            Action::Kernel(f) => {
                if let Some(k) = self.kernel(f) {
                    engine::guard(|| k.plan.undo());
                }
                self.plan.last_joins.clear();
            }
            Action::Fix(fix) => {
                self.edits.revert(fix);
                self.issues = house::find_issues(&self.edits);
            }
        }
        self.redo.push(a);
    }

    pub fn redo(&mut self) {
        let Some(a) = self.redo.pop() else { return };
        match a {
            Action::Kernel(f) => {
                if let Some(k) = self.kernel(f) {
                    engine::guard(|| k.plan.redo());
                }
            }
            Action::Fix(fix) => {
                self.edits.apply(fix);
                self.issues = house::find_issues(&self.edits);
            }
        }
        self.undo.push(a);
    }

    /// Walls the user added on a floor (not part of the sample), for drawing.
    pub fn user_walls(&mut self, floor: usize) -> Vec<sth_kernel::WallSeg> {
        let Some(k) = self.kernel(floor) else {
            return Vec::new();
        };
        let base = k.base.clone();
        engine::guard(|| k.plan.walls())
            .unwrap_or_default()
            .into_iter()
            .filter(|w| !base.contains(&w.id))
            .collect()
    }

    pub fn detected_rooms(&mut self, floor: usize) -> Option<usize> {
        let k = self.kernel(floor)?;
        engine::guard(|| k.plan.rooms().len())
    }
}

/// Built-up area of the model, m² (both floors, outer faces).
pub fn built_up_m2() -> f64 {
    sample::WIDTH * sample::DEPTH * 2.0
}

pub fn sqft(m2: f64) -> f64 {
    m2 * 10.763_910_4
}

/// Named rooms (not extras, not voids) and bedrooms.
pub fn room_counts() -> (usize, usize) {
    let mut rooms = 0;
    let mut beds = 0;
    for f in 0..2 {
        for r in house::floor(f).rooms.iter().filter(|r| !r.extra && !r.void) {
            rooms += 1;
            if r.kind == RoomKind::Bed {
                beds += 1;
            }
        }
    }
    (rooms, beds)
}

pub fn group_thousands(v: f64) -> String {
    let s = format!("{:.0}", v.round());
    let (neg, digits) = s
        .strip_prefix('-')
        .map_or((false, s.as_str()), |d| (true, d));
    let mut out = String::new();
    for (i, ch) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    if neg {
        format!("-{out}")
    } else {
        out
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.engine.refresh();
        self.whatif.refresh();
        if let Some(mut shots) = self.shots.take() {
            shots.step(self, &ctx);
            self.shots = Some(shots);
        }
        self.shortcuts(&ctx);
        match self.screen {
            Screen::Start => screens::start::show(self, ui),
            Screen::Wizard => screens::wizard::show(self, ui),
            Screen::Layouts => screens::layouts::show(self, ui),
            Screen::Editor => self.editor(ui),
        }
        if self.show_help {
            help_window(&ctx, &mut self.show_help);
        }
    }
}

impl App {
    fn shortcuts(&mut self, ctx: &egui::Context) {
        if self.screen != Screen::Editor {
            return;
        }
        let (undo, redo, esc) = ctx.input(|i| {
            let cmd = i.modifiers.command;
            (
                cmd && !i.modifiers.shift && i.key_pressed(egui::Key::Z),
                cmd && (i.key_pressed(egui::Key::Y)
                    || (i.modifiers.shift && i.key_pressed(egui::Key::Z))),
                i.key_pressed(egui::Key::Escape),
            )
        });
        if undo {
            self.undo();
        }
        if redo {
            self.redo();
        }
        if esc {
            self.plan.wall_start = None;
            self.plan.tool = Tool::Select;
        }
    }

    fn editor(&mut self, ui: &mut egui::Ui) {
        egui::Panel::top("title")
            .exact_size(TITLE_BAR_H)
            .frame(
                egui::Frame::new()
                    .fill(CHROME)
                    .inner_margin(Margin::symmetric(12, 0)),
            )
            .show(ui, |ui| self.title_bar(ui));
        egui::Panel::top("tabs")
            .exact_size(TABS_H)
            .frame(
                egui::Frame::new()
                    .fill(CHROME)
                    .inner_margin(Margin::symmetric(12, 0))
                    .stroke(Stroke::new(1.0, BORDER)),
            )
            .show(ui, |ui| self.mode_tabs(ui));
        egui::Panel::bottom("summary")
            .exact_size(SUMMARY_H)
            .frame(
                egui::Frame::new()
                    .fill(PANEL)
                    .inner_margin(Margin::symmetric(16, 0))
                    .stroke(Stroke::new(1.0, BORDER)),
            )
            .show(ui, |ui| self.summary_strip(ui));
        if self.advanced {
            egui::Panel::bottom("status")
                .exact_size(STATUS_H)
                .frame(
                    egui::Frame::new()
                        .fill(CHROME)
                        .inner_margin(Margin::symmetric(12, 0)),
                )
                .show(ui, |ui| self.status_bar(ui));
        }
        let left_w = if self.advanced { PALETTE_W } else { TOOLBAR_W };
        egui::Panel::left("tools")
            .exact_size(left_w)
            .frame(
                egui::Frame::new()
                    .fill(CHROME)
                    .inner_margin(Margin::same(8))
                    .stroke(Stroke::new(1.0, BORDER)),
            )
            .show(ui, |ui| {
                if self.advanced {
                    self.palette(ui);
                } else {
                    self.toolbar(ui);
                }
            });
        egui::Panel::right("inspector")
            .default_size(INSPECTOR_W)
            .min_size(280.0)
            .max_size(420.0)
            .frame(
                egui::Frame::new()
                    .fill(PANEL)
                    .inner_margin(Margin::same(16))
                    .stroke(Stroke::new(1.0, BORDER)),
            )
            .show(ui, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| match self.tab {
                    Tab::Plan => screens::plan::inspector(self, ui),
                    Tab::View3d => screens::view3d::inspector(self, ui),
                    Tab::Structure => screens::structure::inspector(self, ui),
                    Tab::BuildPlan => screens::schedule::inspector(self, ui),
                    Tab::Cost => screens::cost::inspector(self, ui),
                    Tab::Checks => screens::checks::inspector(self, ui),
                });
            });
        egui::CentralPanel::default()
            .frame(egui::Frame::new().fill(CANVAS))
            .show(ui, |ui| match self.tab {
                Tab::Plan => screens::plan::central(self, ui),
                Tab::View3d => screens::view3d::central(self, ui),
                Tab::Structure => screens::structure::central(self, ui),
                Tab::BuildPlan => screens::schedule::central(self, ui),
                Tab::Cost => screens::cost::central(self, ui),
                Tab::Checks => screens::checks::central(self, ui),
            });
    }

    fn title_bar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_centered(|ui| {
            icons::app_mark(ui, 26.0);
            if ui
                .add(
                    egui::Label::new(RichText::new("Sthapati").strong().color(INK))
                        .sense(Sense::click()),
                )
                .on_hover_text("Back to the start screen")
                .clicked()
            {
                self.screen = Screen::Start;
            }
            ui.label(secondary("·"));
            ui.label(RichText::new("Maple Row House").strong().color(INK));
            ui.label(secondary("Sample home, not saved").size(SMALL));
            ui.add_space(12.0);
            egui::MenuBar::new().ui(ui, |ui| {
                ui.menu_button("File", |ui| {
                    if ui.button("New home").clicked() {
                        self.screen = Screen::Start;
                        ui.close();
                    }
                    ui.add_enabled(false, egui::Button::new("Open"))
                        .on_disabled_hover_text("Saving and opening files is coming next");
                    if ui.button("Quit").clicked() {
                        ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                });
                ui.menu_button("Edit", |ui| {
                    if ui
                        .add_enabled(self.can_undo(), egui::Button::new("Undo"))
                        .clicked()
                    {
                        self.undo();
                        ui.close();
                    }
                    if ui
                        .add_enabled(self.can_redo(), egui::Button::new("Redo"))
                        .clicked()
                    {
                        self.redo();
                        ui.close();
                    }
                });
                ui.menu_button("View", |ui| {
                    for (tab, name) in TABS {
                        if ui.button(name).clicked() {
                            self.tab = tab;
                            ui.close();
                        }
                    }
                });
                ui.menu_button("Help", |ui| {
                    if ui.button("How Sthapati works").clicked() {
                        self.show_help = true;
                        ui.close();
                    }
                });
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.add_enabled(
                    false,
                    egui::Button::new(
                        RichText::new(if self.advanced {
                            "Export"
                        } else {
                            "Share and print"
                        })
                        .strong(),
                    )
                    .min_size(Vec2::new(0.0, 34.0)),
                )
                .on_disabled_hover_text("Plan sheets and exports are coming next");
                ui.add_space(8.0);
                if switch(ui, &mut self.advanced, "Advanced").changed() {
                    self.show_details = self.advanced;
                }
                ui.add_space(8.0);
                let redo = ui
                    .add_enabled(
                        self.can_redo(),
                        egui::Button::new("Redo").min_size(Vec2::new(0.0, 34.0)),
                    )
                    .on_hover_text("Redo (Ctrl+Y)")
                    .on_disabled_hover_text("Nothing to redo");
                if redo.clicked() {
                    self.redo();
                }
                let undo = ui
                    .add_enabled(
                        self.can_undo(),
                        egui::Button::new("Undo").min_size(Vec2::new(0.0, 34.0)),
                    )
                    .on_hover_text("Undo (Ctrl+Z)")
                    .on_disabled_hover_text("Nothing to undo yet");
                if undo.clicked() {
                    self.undo();
                }
            });
        });
    }

    fn mode_tabs(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_centered(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            for (tab, name) in TABS {
                let on = self.tab == tab;
                let label = if tab == Tab::Checks && !self.issues.is_empty() {
                    format!("{name} ({})", self.issues.len())
                } else {
                    name.to_string()
                };
                let text = if on {
                    RichText::new(label).strong().color(ACCENT_INK)
                } else {
                    RichText::new(label).color(INK_2)
                };
                let r = ui.add(
                    egui::Button::new(text)
                        .fill(Color32::TRANSPARENT)
                        .stroke(Stroke::NONE)
                        .min_size(Vec2::new(0.0, TABS_H - 4.0)),
                );
                if on {
                    let b = r.rect;
                    ui.painter().rect_filled(
                        egui::Rect::from_min_max(
                            Pos2::new(b.left() + 6.0, b.bottom() - 1.0),
                            Pos2::new(b.right() - 6.0, b.bottom() + 2.0),
                        ),
                        CornerRadius::ZERO,
                        ACCENT,
                    );
                }
                if r.clicked() {
                    self.tab = tab;
                }
            }
        });
    }

    fn toolbar(&mut self, ui: &mut egui::Ui) {
        ui.spacing_mut().item_spacing.y = 6.0;
        let plan = self.tab == Tab::Plan;
        let items: [(Icon, &str, bool); 7] = [
            (Icon::Room, "Rooms", plan && self.plan.focus == Focus::Rooms),
            (
                Icon::DoorWin,
                "Doors and windows",
                plan && self.plan.focus == Focus::Openings,
            ),
            (
                Icon::Sofa,
                "Furniture",
                plan && self.plan.focus == Focus::Furniture,
            ),
            (
                Icon::Stair,
                "Stairs",
                plan && self.plan.focus == Focus::Stairs,
            ),
            (Icon::Cube, "3D", self.tab == Tab::View3d),
            (Icon::Coins, "Cost", self.tab == Tab::Cost),
            (Icon::Help, "Help", self.show_help),
        ];
        for (i, (icon, label, active)) in items.into_iter().enumerate() {
            if icons::big_tool_button(ui, icon, label, active).clicked() {
                match i {
                    0 => self.plan_focus(Focus::Rooms),
                    1 => self.plan_focus(Focus::Openings),
                    2 => {
                        self.plan_focus(Focus::Furniture);
                        self.plan.layers.furniture = true;
                    }
                    3 => {
                        self.plan_focus(Focus::Stairs);
                        self.plan.floor = 0;
                    }
                    4 => self.tab = Tab::View3d,
                    5 => self.tab = Tab::Cost,
                    _ => self.show_help = !self.show_help,
                }
            }
        }
    }

    fn plan_focus(&mut self, f: Focus) {
        self.tab = Tab::Plan;
        self.plan.focus = f;
        self.plan.tool = Tool::Select;
        self.plan.wall_start = None;
    }

    fn palette(&mut self, ui: &mut egui::Ui) {
        ui.spacing_mut().item_spacing.y = 4.0;
        let tools = [
            "Select",
            "Wall",
            "Room",
            "Door",
            "Window",
            "Stair",
            "Column",
            "Furniture",
            "Dimension",
            "Constraint",
            "Measure",
            "Section",
        ];
        for (i, name) in tools.iter().enumerate() {
            let active = self.tab == Tab::Plan
                && ((i == 0 && self.plan.tool == Tool::Select)
                    || (i == 1 && self.plan.tool == Tool::DrawWall));
            let enabled = i <= 1;
            let text = RichText::new(*name).size(12.0).color(if active {
                Color32::WHITE
            } else if enabled {
                INK
            } else {
                DISABLED
            });
            let b = egui::Button::new(text)
                .fill(if active { ACCENT } else { Color32::TRANSPARENT })
                .stroke(Stroke::NONE)
                .min_size(Vec2::new(ui.available_width(), 36.0));
            let r = ui.add_enabled(enabled, b);
            let r = if enabled {
                r.on_hover_text(if i == 0 { "Select (V)" } else { "Wall (W)" })
            } else {
                r.on_disabled_hover_text("Not in this build yet")
            };
            if r.clicked() {
                self.tab = Tab::Plan;
                self.plan.tool = if i == 0 { Tool::Select } else { Tool::DrawWall };
                self.plan.wall_start = None;
            }
        }
    }

    fn summary_strip(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_centered(|ui| {
            ui.spacing_mut().item_spacing.x = 28.0;
            let a = built_up_m2();
            stat(
                ui,
                "Built-up area",
                &format!("{a:.1} m² ({} sq ft)", group_thousands(sqft(a))),
            );
            let (rooms, beds) = room_counts();
            stat(ui, "Rooms", &format!("{rooms}, {beds} BHK"));
            let cost = self
                .engine
                .cost
                .as_ref()
                .map(|c| engine::lakh(c.total))
                .unwrap_or_else(|| "Not ready".into());
            stat(ui, "Estimated cost", &cost);
            let n = self.issues.len();
            let (fg, bg, text) = if n == 0 {
                (
                    OK_TEXT,
                    Color32::from_rgb(0xDC, 0xFC, 0xE7),
                    "Nothing to fix".to_string(),
                )
            } else {
                (
                    WARN_CHIP,
                    WARN_BG,
                    format!("{n} thing{} to fix", if n == 1 { "" } else { "s" }),
                )
            };
            let r = ui.add(
                egui::Button::new(RichText::new(text).strong().color(fg))
                    .fill(bg)
                    .stroke(Stroke::NONE)
                    .corner_radius(CornerRadius::same(4))
                    .min_size(Vec2::new(0.0, 30.0)),
            );
            if r.on_hover_text("Open Checks").clicked() {
                self.tab = Tab::Checks;
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(secondary(
                    "Sample home: changes are kept until you close the app",
                ));
            });
        });
    }

    fn status_bar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_centered(|ui| {
            ui.spacing_mut().item_spacing.x = 16.0;
            let (x, y) = self.plan.hover.unwrap_or((0.0, 0.0));
            ui.label(num(format!("x {x:.2} m  y {y:.2} m")));
            ui.label(secondary("Snap: 0.05 m grid, horizontal and vertical"));
            ui.label(secondary(format!(
                "Floor: {}",
                house::FLOOR_NAMES[self.plan.floor]
            )));
            if let Some(v) = self.plan.view {
                ui.label(num(format!("Zoom {:.0} px/m", v.ppm)));
            }
            ui.label(
                RichText::new(format!("Rebuild {:.1} ms", self.engine.last_ms))
                    .font(mono(NUMBERS))
                    .color(OK_TEXT),
            );
        });
    }
}

fn stat(ui: &mut egui::Ui, label: &str, value: &str) {
    ui.vertical(|ui| {
        ui.add_space(10.0);
        ui.spacing_mut().item_spacing.y = 2.0;
        ui.label(secondary(label).size(SMALL));
        ui.label(RichText::new(value).strong().color(INK));
    });
}

/// An on/off switch with its label; the state is also given in words.
pub fn switch(ui: &mut egui::Ui, on: &mut bool, label: &str) -> egui::Response {
    ui.horizontal(|ui| {
        let size = Vec2::new(36.0, 20.0);
        let (rect, mut resp) = ui.allocate_exact_size(size, Sense::click());
        if resp.clicked() {
            *on = !*on;
            resp.mark_changed();
        }
        let p = ui.painter();
        let track = if *on { ACCENT } else { FIELD_BORDER };
        p.rect_filled(rect, CornerRadius::same(10), track);
        let cx = if *on {
            rect.right() - 10.0
        } else {
            rect.left() + 10.0
        };
        p.circle_filled(Pos2::new(cx, rect.center().y), 7.0, Color32::WHITE);
        if resp.has_focus() {
            p.rect_stroke(
                rect.expand(3.0),
                CornerRadius::same(12),
                Stroke::new(2.0, ACCENT),
                StrokeKind::Outside,
            );
        }
        ui.label(RichText::new(label).color(INK));
        resp.on_hover_text(if *on { "On" } else { "Off" })
    })
    .inner
}

fn help_window(ctx: &egui::Context, open: &mut bool) {
    egui::Window::new("How Sthapati works")
        .open(open)
        .collapsible(false)
        .resizable(false)
        .default_width(420.0)
        .show(ctx, |ui| {
            ui.label(format!(
                "Plan: click a room to see its size. Use Draw a wall to add walls; ends within {:.0} mm join by themselves.",
                sth_kernel::JOIN_TOLERANCE * 1000.0
            ));
            ui.label("Structure: pillar, beam and rod sizes for the house, in plain words.");
            ui.label("Cost (5D): the estimate in lakh, and materials by build phase, part of the house or floor.");
            ui.label("Checks: problems found in the plan, each with one fix. Every fix can be undone.");
            ui.label(secondary("Structural results are preliminary and must be checked and signed by a qualified structural engineer."));
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn demo_wall_joins_both_ends_and_undo_restores_the_plan() {
        let mut plan = sth_kernel::plan_from_floor(&house::floor(0));
        let before = plan.hash();
        let rooms_before = plan.rooms().len();
        let res = plan.add_wall((0.15, 5.5), (5.1575, 5.5), sample::T_INT);
        assert_eq!(res.joins.len(), 2, "{:?}", res.joins);
        assert!(res.joins.iter().all(|j| j.kind == sth_kernel::JoinKind::T));
        assert_eq!(plan.rooms().len(), rooms_before + 1);
        assert!(plan.undo());
        assert_eq!(plan.hash(), before);
    }

    #[test]
    fn summary_strip_numbers_come_from_the_model() {
        assert!((built_up_m2() - 171.36).abs() < 1e-9);
        assert_eq!(group_thousands(sqft(built_up_m2())), "1,845");
        assert_eq!(room_counts(), (10, 3));
    }
}
