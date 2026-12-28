#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod jvm;
mod modrinth;
mod mods;
mod update;

use eframe::egui::{self, Color32, RichText, Stroke};
use modrinth::{Hit, Modrinth};
use std::sync::mpsc::{channel, Receiver};

const SAGE: Color32 = Color32::from_rgb(0x9b, 0xc4, 0x82);
const BG: Color32 = Color32::from_rgb(0x0a, 0x0a, 0x0c);
const CARD: Color32 = Color32::from_rgb(0x12, 0x12, 0x15);
const LINE: Color32 = Color32::from_rgb(0x1e, 0x1e, 0x24);
const LOGO: &[u8] = include_bytes!("../assets/logo.png");

#[derive(PartialEq, Clone, Copy)]
enum Tab { Play, Mods, Settings }
enum Msg { Status(String), Results(Vec<Hit>), Update(Option<update::Release>), Quit }

struct App {
    api: Modrinth,
    logo: egui::TextureHandle,
    tab: Tab,
    mc: String,
    query: String,
    status: String,
    hits: Vec<Hit>,
    update: Option<update::Release>,
    job: Option<Receiver<Msg>>,
}

impl App {
    fn run(&mut self, ctx: &egui::Context, f: impl FnOnce(Modrinth) -> anyhow::Result<Msg> + Send + 'static) {
        let (tx, rx) = channel();
        let (api, ctx) = (self.api.clone(), ctx.clone());
        self.job = Some(rx);
        self.status = "Arbeite …".into();
        std::thread::spawn(move || {
            let _ = tx.send(f(api).unwrap_or_else(|e| Msg::Status(format!("Fehler: {e:#}"))));
            ctx.request_repaint();
        });
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        if let Some(msg) = self.job.as_ref().and_then(|r| r.try_recv().ok()) {
            self.job = None;
            self.status.clear();
            match msg {
                Msg::Status(s) => self.status = s,
                Msg::Results(h) => self.hits = h,
                Msg::Update(u) => {
                    if u.is_none() { self.status = "Kein Update gefunden".into(); }
                    self.update = u;
                }
                Msg::Quit => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
            }
        }
        let idle = self.job.is_none();

        egui::SidePanel::left("nav").exact_width(180.0).resizable(false).show(ctx, |ui| {
            ui.vertical_centered_justified(|ui| {
                ui.add_space(20.0);
                ui.add(egui::Image::new(&self.logo).max_height(110.0));
                ui.label(RichText::new("V E X I L").size(18.0).color(Color32::WHITE));
                ui.add_space(24.0);
                for (tab, name) in [(Tab::Play, "Spielen"), (Tab::Mods, "Mods"), (Tab::Settings, "Einstellungen")] {
                    ui.selectable_value(&mut self.tab, tab, name);
                }
            });
        });

        egui::CentralPanel::default().show(ctx, |ui| {
            ui.add_space(16.0);
            if let Some(r) = self.update.clone() {
                let text = format!("Update {} installieren", r.tag_name);
                if ui.add_enabled(idle, egui::Button::new(text)).clicked() {
                    self.run(ctx, move |_| update::install(&r).map(|_| Msg::Quit));
                }
                ui.separator();
            }
            match self.tab {
                Tab::Play => {
                    ui.heading("Bereit, wenn du es bist.");
                    ui.label(format!("Minecraft {} · Fabric", self.mc));
                    let play = egui::Button::new(RichText::new("SPIELEN").size(22.0).color(BG))
                        .fill(SAGE).min_size([240.0, 56.0].into());
                    ui.add_enabled(false, play).on_disabled_hover_text("Spielstart folgt");
                    if ui.add_enabled(idle, egui::Button::new("Core-Mods synchronisieren")).clicked() {
                        let mc = self.mc.clone();
                        self.run(ctx, move |a| mods::sync_core(&a, &mc).map(Msg::Status));
                    }
                }
                Tab::Mods => {
                    ui.horizontal(|ui| {
                        ui.text_edit_singleline(&mut self.query);
                        if ui.add_enabled(idle, egui::Button::new("Suchen")).clicked() {
                            let (q, mc) = (self.query.clone(), self.mc.clone());
                            self.run(ctx, move |a| a.search(&q, &mc).map(Msg::Results));
                        }
                    });
                    let mut pick = None;
                    egui::ScrollArea::vertical().max_height(ui.available_height() - 30.0).show(ui, |ui| {
                        for h in &self.hits {
                            ui.horizontal(|ui| {
                                if ui.add_enabled(idle, egui::Button::new("Installieren")).clicked() {
                                    pick = Some(h.project_id.clone());
                                }
                                ui.label(RichText::new(&h.title).strong().color(Color32::WHITE));
                            });
                            ui.label(&h.description);
                            ui.separator();
                        }
                    });
                    if let Some(id) = pick {
                        let mc = self.mc.clone();
                        self.run(ctx, move |a| mods::add_user_mod(&a, &mc, &id).map(Msg::Status));
                    }
                }
                Tab::Settings => {
                    ui.heading("Einstellungen");
                    ui.label(format!("Version {}", update::VERSION));
                    if ui.add_enabled(idle, egui::Button::new("Nach Updates suchen")).clicked() {
                        self.run(ctx, |_| update::check().map(Msg::Update));
                    }
                    ui.label(format!("JVM (Java 21): {}", jvm::args(21, jvm::ram_mb()).join(" ")));
                }
            }
            ui.colored_label(SAGE, &self.status);
        });
    }
}

fn theme(ctx: &egui::Context) {
    let mut v = egui::Visuals::dark();
    v.panel_fill = BG;
    v.extreme_bg_color = CARD;
    v.selection.bg_fill = SAGE;
    v.selection.stroke.color = BG;
    for w in [&mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active] {
        w.rounding = 4.0.into();
    }
    v.widgets.inactive.weak_bg_fill = CARD;
    v.widgets.inactive.bg_stroke = Stroke::new(1.0, LINE);
    v.widgets.hovered.bg_stroke = Stroke::new(1.0, SAGE);
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, LINE);
    ctx.set_visuals(v);
    ctx.style_mut(|s| {
        s.spacing.item_spacing = [10.0, 12.0].into();
        s.spacing.button_padding = [14.0, 8.0].into();
    });
}

fn main() -> anyhow::Result<()> {
    let api = Modrinth::new()?;
    let icon = eframe::icon_data::from_png_bytes(LOGO)?;
    let image = egui::ColorImage::from_rgba_unmultiplied([icon.width as usize, icon.height as usize], &icon.rgba);
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([900.0, 560.0])
            .with_min_inner_size([720.0, 480.0])
            .with_icon(std::sync::Arc::new(icon)),
        ..Default::default()
    };
    eframe::run_native("Vexil", options, Box::new(move |cc| {
        theme(&cc.egui_ctx);
        let logo = cc.egui_ctx.load_texture("logo", image, egui::TextureOptions::LINEAR);
        let mut app = App {
            api, logo, tab: Tab::Play, mc: "1.21.11".into(), query: String::new(),
            status: String::new(), hits: vec![], update: None, job: None,
        };
        app.run(&cc.egui_ctx, |_| update::check().map(Msg::Update));
        Ok(Box::new(app))
    })).map_err(|e| anyhow::anyhow!("{e}"))
}
