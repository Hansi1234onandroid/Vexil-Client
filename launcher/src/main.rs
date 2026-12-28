#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod jvm;
mod modrinth;
mod mods;
mod official;
mod update;

use anyhow::Context as _;
use eframe::egui::{self, pos2, vec2, Align2, Color32, FontId, RichText, Sense, Stroke};
use modrinth::{Hit, Modrinth};
use std::sync::mpsc::{channel, Receiver};

const SAGE: Color32 = Color32::from_rgb(0x9b, 0xc4, 0x82);
const BG: Color32 = Color32::from_rgb(0x0d, 0x0f, 0x1a);
const CARD: Color32 = Color32::from_rgb(0x17, 0x1a, 0x2a);
const LINE: Color32 = Color32::from_rgb(0x28, 0x2d, 0x44);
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

fn accent(tab: Tab) -> Color32 {
    match tab {
        Tab::Play => SAGE,
        Tab::Mods => Color32::from_rgb(0x5b, 0xb8, 0xf5),
        Tab::Versions => Color32::from_rgb(0xa7, 0x8b, 0xfa),
        Tab::Friends => Color32::from_rgb(0xf4, 0x72, 0xb6),
        Tab::Cosmetics => Color32::from_rgb(0xfb, 0xbf, 0x24),
        Tab::Settings => Color32::from_rgb(0x2d, 0xd4, 0xbf),
    }
}

/// Abgerundete Fläche mit Farbverlauf von oben nach unten.
fn gradient(p: &egui::Painter, r: egui::Rect, rad: f32, top: Color32, bottom: Color32) {
    let color = |y: f32| mix(top, bottom, ((y - r.top()) / r.height()).clamp(0.0, 1.0));
    let mut m = egui::Mesh::default();
    m.colored_vertex(r.center(), color(r.center().y));
    let corners = [
        (r.right() - rad, r.bottom() - rad), (r.left() + rad, r.bottom() - rad),
        (r.left() + rad, r.top() + rad), (r.right() - rad, r.top() + rad),
    ];
    for (i, (x, y)) in corners.into_iter().enumerate() {
        for step in 0..=6 {
            let a = (i as f32 + step as f32 / 6.0) * std::f32::consts::FRAC_PI_2;
            let at = pos2(x + rad * a.cos(), y + rad * a.sin());
            m.colored_vertex(at, color(at.y));
        }
    }
    for i in 0..28 {
        m.add_triangle(0, 1 + i, 1 + (i + 1) % 28);
    }
    p.add(egui::Shape::mesh(m));
}

/// Startbild: Abendhimmel, Sonne und eine eigene Blocklandschaft.
fn hero(ui: &mut egui::Ui, version: &str) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 200.0), Sense::hover());
    let p = ui.painter();
    gradient(p, r, 22.0, Color32::from_rgb(0x3b, 0x2f, 0x7a), Color32::from_rgb(0xe0, 0x7a, 0x5f));
    p.circle_filled(pos2(r.right() - 90.0, r.top() + 62.0), 30.0, Color32::from_rgb(0xff, 0xd1, 0x66));
    let columns = ((r.width() - 40.0) / 24.0) as usize;
    let w = (r.width() - 40.0) / columns as f32;
    for i in 0..columns {
        let h = 24.0 + ((i * 7 + i / 3) % 5) as f32 * 9.0;
        let x = r.left() + 20.0 + i as f32 * w;
        let block = egui::Rect::from_min_max(pos2(x, r.bottom() - h), pos2(x + w + 0.5, r.bottom()));
        p.rect_filled(block, 0.0, Color32::from_rgb(0x24, 0x4a, 0x3a));
        p.rect_filled(egui::Rect::from_min_size(block.min, vec2(w + 0.5, 7.0)), 0.0, SAGE);
    }
    let at = r.left_top() + vec2(28.0, 26.0);
    p.text(at, Align2::LEFT_TOP, "VEXIL CLIENT", FontId::proportional(14.0), TEXT);
    p.text(at + vec2(0.0, 22.0), Align2::LEFT_TOP, format!("Minecraft {version}"), FontId::proportional(36.0), Color32::WHITE);
    p.text(at + vec2(0.0, 68.0), Align2::LEFT_TOP, "Fabric · Java 21", FontId::proportional(15.0), TEXT);
}

/// Farbige Kachel, die beim Überfahren leicht angehoben wird.
fn tile(ui: &mut egui::Ui, width: f32, title: &str, sub: &str, color: Color32) -> egui::Response {
    let (r, res) = ui.allocate_exact_size(vec2(width, 96.0), Sense::click());
    let hover = ui.ctx().animate_bool_with_time(res.id, res.hovered(), 0.15);
    let down = if res.is_pointer_button_down_on() { 3.0 } else { 0.0 };
    let body = r.shrink(down).translate(vec2(0.0, -4.0 * hover));
    let p = ui.painter();
    gradient(p, body, 18.0, mix(CARD, color, 0.45 + 0.2 * hover), mix(CARD, color, 0.12));
    p.text(body.left_top() + vec2(16.0, 20.0), Align2::LEFT_TOP, title, FontId::proportional(18.0), Color32::WHITE);
    p.text(body.left_top() + vec2(16.0, 52.0), Align2::LEFT_TOP, sub, FontId::proportional(13.0), TEXT);
    res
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
        (mix(LINE, ui.visuals().hyperlink_color, 0.25), mix(LINE, ui.visuals().hyperlink_color, 0.45), TEXT)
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
    let color = ui.visuals().hyperlink_color;
    let shown = egui::Frame::none().fill(CARD).stroke(Stroke::new(1.0, mix(LINE, color, 0.35))).rounding(18.0).inner_margin(20.0)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui);
        });
    let r = shown.response.rect;
    let stripe = egui::Rect::from_min_max(pos2(r.left() + 7.0, r.top() + 18.0), pos2(r.left() + 11.0, r.bottom() - 18.0));
    ui.painter().rect_filled(stripe, 2.0, color);
}

fn entry(ui: &mut egui::Ui, title: &str, tag: &str, text: &str) {
    card(ui, |ui| {
        ui.horizontal(|ui| {
            ui.label(RichText::new(title).size(18.0).color(TEXT));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(RichText::new(tag).small().color(ui.visuals().hyperlink_color));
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
            gradient(ui.painter(), ui.max_rect().expand(14.0), 0.0, mix(CARD, accent(self.tab), 0.16), CARD);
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
                ui.painter().rect_filled(mark, 20.0, accent(self.tab).gamma_multiply(0.22));
            }
            for (tab, name, (rect, res)) in &items {
                let hover = ui.ctx().animate_bool_with_time(res.id, res.hovered(), 0.15);
                let color = if *tab == self.tab { Color32::WHITE } else { mix(MUTE, TEXT, hover) };
                let icon = egui::Rect::from_center_size(pos2(rect.left() + 22.0, rect.center().y), vec2(24.0, 24.0));
                ui.painter().rect_filled(icon.expand(hover * 2.0), 8.0, accent(*tab));
                ui.painter().text(icon.center(), Align2::CENTER_CENTER, &name[..1], FontId::proportional(14.0), BG);
                let at = pos2(rect.left() + 44.0 + hover * 4.0, rect.center().y);
                ui.painter().text(at, Align2::LEFT_CENTER, *name, FontId::proportional(16.0), color);
            }
        });

        egui::CentralPanel::default().show(ctx, |ui| {
            let tint = accent(self.tab);
            gradient(ui.painter(), ui.max_rect().expand(8.0), 0.0, mix(BG, tint, 0.22), BG);
            ui.visuals_mut().hyperlink_color = tint;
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
                    ui.heading(RichText::new(title).color(accent(self.tab)));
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
            Tab::Play => {
                hero(ui, &self.mc);
                let w = ui.available_width();
                if btn(ui, "SPIELEN", w, 64.0, true).clicked() && idle {
                    let mc = self.mc.clone();
                    self.run(ctx, move |a| official::play(&a, &mc).map(Msg::Status));
                }
                ui.label("Anmeldung und Start laufen über den offiziellen Minecraft Launcher.");
                let mut go = None;
                let mut sync = false;
                ui.horizontal(|ui| {
                    let w = (ui.available_width() - 2.0 * ui.spacing().item_spacing.x) / 3.0;
                    if tile(ui, w, "Mods", "Auf Modrinth suchen", accent(Tab::Mods)).clicked() { go = Some(Tab::Mods); }
                    sync = tile(ui, w, "Core-Mods", "Jetzt synchronisieren", accent(Tab::Versions)).clicked();
                    if tile(ui, w, "Cosmetics", "Bald verfügbar", accent(Tab::Cosmetics)).clicked() { go = Some(Tab::Cosmetics); }
                });
                if let Some(tab) = go {
                    self.tab = tab;
                    self.since = ui.input(|i| i.time);
                }
                if sync && idle {
                    let mc = self.mc.clone();
                    self.run(ctx, move |a| mods::sync_core(&a, &mc).map(Msg::Status));
                }
            }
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
                    ui.label("Anmelden, abmelden und Accounts wechseln kannst du im offiziellen Minecraft Launcher.");
                    ui.label("Vexil ist kein offizielles Minecraft-Produkt und nicht mit Mojang oder Microsoft verbunden.");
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
