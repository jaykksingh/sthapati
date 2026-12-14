//! `sthapati --screenshot DIR`: walk through the main screens, save each one as
//! a PNG in DIR, then quit. Used to keep docs/screenshots up to date.

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use eframe::egui;
use sth_engineering::GroupBy;

use crate::app::{App, CostView, Focus, Screen, Tab, Tool};

type Setup = fn(&mut App);

const SHOTS: &[(&str, Setup)] = &[
    ("01-start", |a| a.screen = Screen::Start),
    ("02-wizard", |a| {
        a.screen = Screen::Wizard;
        a.wizard.step = 2;
    }),
    ("03-layouts", |a| a.screen = Screen::Layouts),
    ("04-plan-ground", |a| {
        a.open_editor(Tab::Plan);
        a.plan.floor = 0;
        a.plan.focus = Focus::Rooms;
        a.plan.selected_room = Some("living");
        a.plan.view = None;
    }),
    ("05-plan-first-structure", |a| {
        a.open_editor(Tab::Plan);
        a.plan.floor = 1;
        a.plan.selected_room = None;
        a.plan.layers.structure = true;
        a.plan.layers.furniture = false;
        a.plan.view = None;
    }),
    ("06-draw-wall", |a| {
        a.open_editor(Tab::Plan);
        a.plan.floor = 0;
        a.plan.layers.structure = false;
        a.plan.layers.furniture = true;
        a.plan.tool = Tool::DrawWall;
        a.plan.view = None;
        // A wall across the living room, from the outer wall to the hall wall:
        // both ends land on walls and join by themselves.
        a.add_wall((0.15, 5.5), (5.1575, 5.5));
    }),
    ("07-wall-undone", |a| {
        a.undo();
        a.plan.message = None;
    }),
    ("08-3d", |a| {
        a.plan.tool = Tool::Select;
        a.open_editor(Tab::View3d);
    }),
    ("09-structure", |a| a.open_editor(Tab::Structure)),
    ("10-structure-5-floors", |a| {
        a.open_editor(Tab::Structure);
        crate::screens::structure::set_storeys(a, 5);
    }),
    ("11-build-plan", |a| {
        crate::screens::structure::set_storeys(a, 2);
        a.open_editor(Tab::BuildPlan);
    }),
    ("12-cost", |a| {
        a.open_editor(Tab::Cost);
        a.cost_view = CostView::Estimate;
    }),
    ("13-materials", |a| {
        a.open_editor(Tab::Cost);
        a.cost_view = CostView::Materials;
        a.mat_group = GroupBy::Phase;
    }),
    ("14-checks", |a| a.open_editor(Tab::Checks)),
    ("15-checks-fixed", |a| {
        for fix in a.issues.clone().iter().map(|i| i.fix) {
            a.apply_fix(fix);
        }
    }),
    ("16-advanced", |a| {
        a.open_editor(Tab::Plan);
        a.advanced = true;
        a.show_details = true;
        a.plan.view = None;
    }),
];

/// Frames to wait after switching screens before taking the picture.
const SETTLE: u32 = 6;

pub struct Shots {
    dir: PathBuf,
    index: usize,
    wait: u32,
    saved: Arc<AtomicUsize>,
    requested: bool,
}

impl Shots {
    pub fn new(dir: PathBuf) -> Self {
        Self {
            dir,
            index: 0,
            wait: 0,
            saved: Arc::new(AtomicUsize::new(0)),
            requested: false,
        }
    }

    pub fn step(&mut self, app: &mut App, ctx: &egui::Context) {
        ctx.request_repaint();
        if self.index >= SHOTS.len() {
            if self.saved.load(Ordering::SeqCst) >= SHOTS.len() {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
            return;
        }
        if self.requested {
            if self.saved.load(Ordering::SeqCst) > self.index {
                self.requested = false;
                self.index += 1;
                self.wait = 0;
            }
            return;
        }
        if self.wait == 0 {
            (SHOTS[self.index].1)(app);
        }
        self.wait += 1;
        if self.wait < SETTLE {
            return;
        }
        let path = self.dir.join(format!("{}.png", SHOTS[self.index].0));
        let saved = self.saved.clone();
        let ctx2 = ctx.clone();
        ctx.request_screenshot(move |img| {
            if let Err(e) = write_png(&path, &img) {
                eprintln!("could not save {}: {e}", path.display());
            } else {
                println!("saved {}", path.display());
            }
            saved.fetch_add(1, Ordering::SeqCst);
            ctx2.request_repaint();
        });
        self.requested = true;
    }
}

fn write_png(
    path: &std::path::Path,
    img: &egui::ColorImage,
) -> Result<(), Box<dyn std::error::Error>> {
    let file = std::fs::File::create(path)?;
    let [w, h] = img.resolution();
    let mut enc = png::Encoder::new(std::io::BufWriter::new(file), w as u32, h as u32);
    enc.set_color(png::ColorType::Rgb);
    enc.set_depth(png::BitDepth::Eight);
    enc.set_compression(png::Compression::High);
    let mut writer = enc.write_header()?;
    let mut data = Vec::with_capacity(w * h * 3);
    for p in img.pixels() {
        data.extend_from_slice(&[p.r(), p.g(), p.b()]);
    }
    writer.write_image_data(&data)?;
    Ok(())
}
