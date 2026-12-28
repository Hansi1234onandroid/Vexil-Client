#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod jvm;
mod modrinth;
mod mods;
mod update;

use anyhow::Context as _;
use eframe::egui::{self, pos2, vec2, Align2, Color32, FontId, RichText, Sense, Stroke};
use modrinth::{Hit, Modrinth};
use std::sync::mpsc::{channel, Receiver};

const SAGE: Color32 = Color32::from_rgb(0x9b, 0xc4, 0x82);
const BG: Color32 = Color32::from_rgb(0x0a, 0x0a, 0x0c);
const CARD: Color32 = Color32::from_rgb(0x12, 0x12, 0x15);
const LINE: Color32 = Color32::from_rgb(0x1e, 0x1e, 0x24);
const TEXT: Color32 = Color32::from_rgb(0xf4, 0xf4, 0xf6);
const MUTE: Color32 = Color32::from_rgb(0xa1, 0xa1, 0xaa);
const LOGO: &[u8] = include_bytes!("../assets/logo.png");

#[derive(PartialEq, Clone, Copy)]
enum Tab { Play, Mods, Versions, Friends, Cosmetics, Settings }
const TABS: [(Tab, &str); 6] = [
    (Tab::Play, "Spielen"), (Tab::Mods, "Mods"), (Tab::Versions, "Versionen"),
    (Tab::Friends, "Freunde"), (Tab::Cosmetics, "Cosmetics"), (Tab::Settings, "Einstellungen"),
];
enum Msg { Status(String), Results(Vec<Hit>), Update(Option<update::Release>), Quit }

struct App {
    api: Modrinth,
    logo: egui::TextureHandle,
    tab: Tab,
    since: f64,
    confirm: bool,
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

fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let f = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t) as u8;
    Color32::from_rgb(f(a.r(), b.r()), f(a.g(), b.g()), f(a.b(), b.b()))
}

/// Runder Button mit Hover-, Druck- und Wellen-Animation. Breite 0 = passend zum Text.
fn btn(ui: &mut egui::Ui, text: &str, width: f32, height: f32, primary: bool) -> egui::Response {
    let font = FontId::proportional(if height > 50.0 { 26.0 } else { 15.0 });
    let width = if width > 0.0 { width } else {
        ui.fonts(|f| f.layout_no_wrap(text.to_owned(), font.clone(), TEXT).size().x) + 40.0
    };
    let (rect, res) = ui.allocate_exact_size(vec2(width, height), Sense::click());
    let ctx = ui.ctx().clone();
    let hover = ctx.animate_bool_with_time(res.id.with("h"), res.hovered(), 0.15);
    let press = ctx.animate_bool_with_time(res.id.with("p"), res.is_pointer_button_down_on(), 0.08);
    let body = rect.shrink(press * 3.0);
    let (base, over, fg) = if primary {
        (SAGE, Color32::from_rgb(0xb2, 0xd6, 0x9b), BG)
    } else {
        (LINE, Color32::from_rgb(0x2c, 0x2c, 0x35), TEXT)
    };
    ui.painter().rect_filled(body, body.height() / 2.0, mix(base, over, hover));
    let now = ui.input(|i| i.time);
    if res.clicked() {
        let at = res.interact_pointer_pos().unwrap_or(rect.center());
        ctx.data_mut(|d| d.insert_temp(res.id, (now, at)));
    }
    if let Some((start, at)) = ctx.data_mut(|d| d.get_temp::<(f64, egui::Pos2)>(res.id)) {
        let k = ((now - start) / 0.4) as f32;
        if k < 1.0 {
            let wave = Color32::WHITE.gamma_multiply(0.25 * (1.0 - k));
            ui.painter().with_clip_rect(body).circle_filled(at, k * rect.width(), wave);
            ctx.request_repaint();
        }
    }
    ui.painter().text(body.center(), Align2::CENTER_CENTER, text, font, fg);
    res
}

fn card(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::none().fill(CARD).stroke(Stroke::new(1.0, LINE)).rounding(18.0).inner_margin(20.0)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui);
        });
}

fn entry(ui: &mut egui::Ui, title: &str, tag: &str, text: &str) {
    card(ui, |ui| {
        ui.horizontal(|ui| {
            ui.label(RichText::new(title).size(18.0).color(TEXT));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(RichText::new(tag).small().color(SAGE));
            });
        });
        ui.label(text);
    });
}

/// Startet den Inno-Setup-Deinstaller neben der EXE.
fn uninstall() -> anyhow::Result<()> {
    let exe = std::env::current_exe()?;
    let dir = exe.parent().context("Programmordner fehlt")?;
    let un = std::fs::read_dir(dir)?.flatten().map(|e| e.path())
        .find(|p| p.file_name().and_then(|n| n.to_str())
            .is_some_and(|n| n.starts_with("unins") && n.ends_with(".exe")))
        .context("Deinstaller nicht gefunden")?;
    std::process::Command::new(un).spawn()?;
    Ok(())
}

/// Vergrößert die Oberfläche mit dem Fenster (1,0 bis 1,6).
fn auto_zoom(ctx: &egui::Context) {
    let size = ctx.screen_rect().size() * ctx.zoom_factor();
    let zoom = (size.x / 900.0).min(size.y / 560.0).clamp(1.0, 1.6);
    let zoom = (zoom * 10.0).floor() / 10.0;
    if (zoom - ctx.zoom_factor()).abs() > 0.05 {
        ctx.set_zoom_factor(zoom);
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
                Msg::Update(u) => self.update = u,
                Msg::Quit => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
            }
        }
        auto_zoom(ctx);
        let idle = self.job.is_none();
        let now = ctx.input(|i| i.time);

        let side = egui::Frame::none().fill(CARD).inner_margin(14.0);
        egui::SidePanel::left("nav").exact_width(210.0).resizable(false).frame(side).show(ctx, |ui| {
            ui.vertical_centered(|ui| {
                ui.add(egui::Image::new(&self.logo).max_height(80.0));
                ui.label(RichText::new("V E X I L").size(18.0).color(TEXT));
            });
            ui.add_space(14.0);
            let items: Vec<_> = TABS.iter()
                .map(|&(tab, name)| (tab, name, ui.allocate_exact_size(vec2(ui.available_width(), 40.0), Sense::click())))
                .collect();
            for (tab, _, (_, res)) in &items {
                if res.clicked() && self.tab != *tab {
                    self.tab = *tab;
                    self.since = now;
                    self.confirm = false;
                }
            }
            // Markierung gleitet zum gewählten Reiter.
            if let Some((_, _, (r, _))) = items.iter().find(|i| i.0 == self.tab) {
                let y = ui.ctx().animate_value_with_time(egui::Id::new("nav"), r.top(), 0.2);
                let mark = egui::Rect::from_min_size(pos2(r.left(), y), r.size());
                ui.painter().rect_filled(mark, 20.0, SAGE.gamma_multiply(0.18));
            }
            for (tab, name, (rect, res)) in &items {
                let hover = ui.ctx().animate_bool_with_time(res.id, res.hovered(), 0.15);
                let color = if *tab == self.tab { SAGE } else { mix(MUTE, TEXT, hover) };
                let at = pos2(rect.left() + 18.0 + hover * 4.0, rect.center().y);
                ui.painter().text(at, Align2::LEFT_CENTER, *name, FontId::proportional(16.0), color);
            }
        });

        egui::CentralPanel::default().show(ctx, |ui| {
            let area = ui.available_rect_before_wrap();
            let width = (area.width() - 48.0).min(720.0);
            let column = egui::Rect::from_center_size(area.center(), vec2(width, area.height()));
            ui.allocate_new_ui(egui::UiBuilder::new().max_rect(column), |ui| {
                egui::ScrollArea::vertical().id_salt(self.tab as usize).auto_shrink([false, false]).show(ui, |ui| {
                    // Weiches Einblenden beim Reiterwechsel.
                    let t = ((now - self.since) / 0.25).clamp(0.0, 1.0) as f32;
                    if t < 1.0 { ctx.request_repaint(); }
                    ui.set_opacity(t);
                    ui.add_space(24.0 + (1.0 - t) * 14.0);
                    let title = TABS.iter().find(|i| i.0 == self.tab).map_or("", |i| i.1);
                    ui.heading(RichText::new(title).color(TEXT));
                    ui.add_space(8.0);
                    if let Some(r) = self.update.clone() {
                        let text = format!("Update {} installieren", r.tag_name);
                        if idle && btn(ui, &text, 0.0, 38.0, true).clicked() {
                            self.run(ctx, move |_| update::install(&r).map(|_| Msg::Quit));
                        }
                    }
                    if !self.status.is_empty() {
                        ui.colored_label(SAGE, &self.status);
                    }
                    self.page(ctx, ui, idle);
                });
            });
        });
    }
}

impl App {
    fn page(&mut self, ctx: &egui::Context, ui: &mut egui::Ui, idle: bool) {
        match self.tab {
            Tab::Play => card(ui, |ui| {
                ui.label(RichText::new(format!("Minecraft {} · Fabric", self.mc)).size(20.0).color(TEXT));
                ui.add_space(12.0);
                let w = ui.available_width();
                ui.add_enabled_ui(false, |ui| btn(ui, "SPIELEN", w, 68.0, true));
                ui.label("Der Spielstart folgt nach dem Microsoft-Login.");
            }),
            Tab::Mods => {
                ui.horizontal(|ui| {
                    let field = egui::TextEdit::singleline(&mut self.query)
                        .hint_text("Mod auf Modrinth suchen")
                        .margin(vec2(14.0, 10.0))
                        .desired_width(ui.available_width() - 140.0);
                    let enter = ui.add(field).lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
                    if (btn(ui, "Suchen", 0.0, 38.0, true).clicked() || enter) && idle {
                        let (q, mc) = (self.query.clone(), self.mc.clone());
                        self.run(ctx, move |a| a.search(&q, &mc).map(Msg::Results));
                    }
                });
                if btn(ui, "Core-Mods synchronisieren", 0.0, 38.0, false).clicked() && idle {
                    let mc = self.mc.clone();
                    self.run(ctx, move |a| mods::sync_core(&a, &mc).map(Msg::Status));
                }
                let mut pick = None;
                for h in &self.hits {
                    card(ui, |ui| {
                        ui.label(RichText::new(&h.title).size(18.0).color(TEXT));
                        ui.label(&h.description);
                        if btn(ui, "Installieren", 0.0, 34.0, false).clicked() {
                            pick = Some(h.project_id.clone());
                        }
                    });
                }
                if let (Some(id), true) = (pick, idle) {
                    let mc = self.mc.clone();
                    self.run(ctx, move |a| mods::add_user_mod(&a, &mc, &id).map(Msg::Status));
                }
            }
            Tab::Versions => {
                entry(ui, "1.21.11", "ausgewählt", "Fabric · Java 21");
                entry(ui, "26.4.1", "geplant", "Fabric · Java 25");
                entry(ui, "1.8.9", "geplant", "Kommt später.");
            }
            Tab::Friends => entry(ui, "Freundesliste", "geplant", "Dafür braucht Vexil zuerst einen eigenen Server."),
            Tab::Cosmetics => {
                entry(ui, "Capes", "geplant", "Sichtbar für andere Vexil-Nutzer.");
                entry(ui, "Hüte und Flügel", "geplant", "Kommt mit dem Cosmetics-Server.");
            }
            Tab::Settings => {
                card(ui, |ui| {
                    ui.label(RichText::new("Accounts").size(18.0).color(TEXT));
                    ui.label("Kein Account angemeldet. Anmelden, Abmelden und mehrere Accounts folgen, sobald Microsoft die App freigeschaltet hat.");
                    ui.add_enabled_ui(false, |ui| btn(ui, "Account hinzufügen", 0.0, 38.0, false));
                });
                card(ui, |ui| {
                    ui.label(RichText::new("Launcher").size(18.0).color(TEXT));
                    ui.label(format!("Version {}", update::VERSION));
                    ui.label(format!("JVM (Java 21): {}", jvm::args(21, jvm::ram_mb()).join(" ")));
                    if btn(ui, "Nach Updates suchen", 0.0, 38.0, false).clicked() && idle {
                        self.run(ctx, |_| update::check().map(|u| match u {
                            None => Msg::Status("Kein Update gefunden".into()),
                            some => Msg::Update(some),
                        }));
                    }
                });
                card(ui, |ui| {
                    ui.label(RichText::new("Deinstallieren").size(18.0).color(TEXT));
                    if !self.confirm {
                        if btn(ui, "Vexil vollständig deinstallieren", 0.0, 38.0, false).clicked() {
                            self.confirm = true;
                        }
                    } else {
                        ui.label("Wirklich deinstallieren? Wähle im nächsten Fenster „Ja“, um auch Mods, Einstellungen und Welten zu löschen.");
                        ui.horizontal(|ui| {
                            if btn(ui, "Ja, deinstallieren", 0.0, 38.0, true).clicked() {
                                match uninstall() {
                                    Ok(()) => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
                                    Err(e) => self.status = format!("Fehler: {e:#}"),
                                }
                            }
                            if btn(ui, "Abbrechen", 0.0, 38.0, false).clicked() {
                                self.confirm = false;
                            }
                        });
                    }
                });
            }
        }
    }
}

fn theme(ctx: &egui::Context) {
    ctx.set_theme(egui::Theme::Dark);
    ctx.options_mut(|o| o.zoom_with_keyboard = false);
    let mut v = egui::Visuals::dark();
    v.panel_fill = BG;
    v.extreme_bg_color = CARD;
    v.selection.bg_fill = SAGE;
    v.selection.stroke.color = BG;
    for w in [&mut v.widgets.inactive, &mut v.widgets.hovered, &mut v.widgets.active] {
        w.rounding = 14.0.into();
    }
    v.widgets.inactive.bg_stroke = Stroke::new(1.0, LINE);
    v.widgets.hovered.bg_stroke = Stroke::new(1.0, SAGE);
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, LINE);
    ctx.set_visuals(v);
    ctx.style_mut(|s| {
        use egui::TextStyle;
        s.spacing.item_spacing = vec2(10.0, 12.0);
        s.text_styles = [
            (TextStyle::Small, FontId::proportional(13.0)),
            (TextStyle::Body, FontId::proportional(15.0)),
            (TextStyle::Button, FontId::proportional(15.0)),
            (TextStyle::Heading, FontId::proportional(30.0)),
            (TextStyle::Monospace, FontId::monospace(14.0)),
        ].into();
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
            api, logo, tab: Tab::Play, since: 0.0, confirm: false, mc: "1.21.11".into(),
            query: String::new(), status: String::new(), hits: vec![], update: None, job: None,
        };
        app.run(&cc.egui_ctx, |_| update::check().map(Msg::Update));
        Ok(Box::new(app))
    })).map_err(|e| anyhow::anyhow!("{e}"))
}
