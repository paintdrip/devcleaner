#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]
mod charts;
mod state;

use devcleaner::{scan, scan_system, size, validate, Report};
use eframe::egui::{self, Color32, RichText, Ui};
use std::{
    collections::HashSet,
    io,
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, AtomicUsize, Ordering},
        Arc,
    },
    thread::{self, JoinHandle},
    time::Duration,
};

const ACCENT: Color32 = Color32::from_rgb(77, 227, 192);
const CARD: Color32 = Color32::from_rgb(26, 34, 49);
const MUTED: Color32 = Color32::from_rgb(162, 178, 200);
const BG: Color32 = Color32::from_rgb(14, 20, 32);
use devcleaner::safety::{risk, Stamp};
const LEVEL: [&str; 3] = ["Низкий", "Средний", "Высокий"];
type Item = (PathBuf, PathBuf, u64, Stamp, String);

#[derive(Clone)]
enum Scope {
    Folder(PathBuf),
    System,
    Caches,
}

struct Job {
    handle: JoinHandle<io::Result<Report>>,
    cancel: Arc<AtomicBool>,
    progress: Arc<AtomicUsize>,
}

#[derive(Default)]
struct App {
    scope: Option<Scope>,
    job: Option<Job>,
    report: Option<Report>,
    message: String,
    search: String,
    age: u64,
    page: usize,
    excluded: Vec<PathBuf>,
    history: String,
    clear_log: bool,
    smoke: bool,
    moved: u64,
    free: Option<u64>,
    history_open: bool,
    exclusions_open: bool,
    filter: usize,
    filtered: Option<Vec<devcleaner::Project>>,
    selected: HashSet<PathBuf>,
    preview: Vec<Item>,
    cleaning: Option<JoinHandle<(Vec<PathBuf>, Vec<String>)>>,
}

fn action(ui: &mut Ui, title: &str) -> bool {
    ui.add(
        egui::Button::new(RichText::new(title).color(BG).strong())
            .fill(ACCENT)
            .corner_radius(8.),
    )
    .clicked()
}

impl App {
    fn start(&mut self, scope: Scope) {
        self.scope = Some(scope.clone());
        self.report = None;
        self.filtered = None;
        self.filter = 0;
        self.message.clear();
        self.selected.clear();
        self.search.clear();
        self.age = 0;
        self.page = 0;
        let cancel = Arc::new(AtomicBool::new(false));
        let progress = Arc::new(AtomicUsize::new(0));
        let (stop, count) = (cancel.clone(), progress.clone());
        let handle = thread::spawn(move || {
            let update = |n| count.store(n, Ordering::Relaxed);
            match scope {
                Scope::Caches => devcleaner::scan_caches(&stop, update),
                Scope::System => scan_system(&stop, update),
                Scope::Folder(root) => scan(&root, &stop, update),
            }
        });
        self.job = Some(Job {
            handle,
            cancel,
            progress,
        });
    }

    fn poll(&mut self, ctx: &egui::Context) {
        if self
            .job
            .as_ref()
            .is_some_and(|job| job.handle.is_finished())
        {
            match self.job.take().unwrap().handle.join() {
                Ok(Ok(report)) => {
                    self.free = report
                        .projects
                        .first()
                        .and_then(|p| fs2::available_space(&p.path).ok());
                    self.report = Some(report);
                }
                Ok(Err(e)) if e.kind() == io::ErrorKind::Interrupted => {
                    self.message = "Сканирование остановлено".into()
                }
                Ok(Err(e)) => self.message = e.to_string(),
                Err(_) => self.message = "Ошибка сканирования".into(),
            }
        }
        if self.cleaning.as_ref().is_some_and(|h| h.is_finished()) {
            self.selected.clear();
            match self.cleaning.take().unwrap().join() {
                Ok((done, errors)) => {
                    self.filtered = None;
                    if self.history_open {
                        self.show_history();
                    }
                    let count = done.len();
                    let moved: HashSet<_> = done.into_iter().collect();
                    if let Some(report) = &mut self.report {
                        for project in &mut report.projects {
                            project.items.retain(|(path, n)| {
                                if moved.contains(path) {
                                    self.moved += n;
                                    false
                                } else {
                                    true
                                }
                            });
                        }
                        self.free = report
                            .projects
                            .first()
                            .and_then(|p| fs2::available_space(&p.path).ok());
                        report
                            .projects
                            .sort_by_cached_key(|p| std::cmp::Reverse(p.bytes()));
                    }
                    self.message = format!(
                        "В корзине: {count}   •   Ошибок: {}   {}",
                        errors.len(),
                        errors.first().map_or("", String::as_str)
                    );
                }
                Err(_) => self.message = "Очистка прервана. Повторите сканирование.".into(),
            }
        }
        if self.job.is_some() || self.cleaning.is_some() {
            ctx.request_repaint_after(Duration::from_millis(100));
        }
    }

    fn confirm(&mut self, ctx: &egui::Context) {
        if self.preview.is_empty() {
            return;
        }
        egui::Modal::new(egui::Id::new("review")).show(ctx, |ui| {
            ui.set_width(570.);
            ui.heading(format!("В корзину  •  {} папок  /  {}", self.preview.len(),
                size(self.preview.iter().map(|i| i.2).sum())));
            ui.label("Папки переместятся целиком, включая локальные изменения. Проверьте dist, build и окружения Python. Закройте сборки. Зависимости может потребоваться установить заново.");
            egui::ScrollArea::vertical().max_height(240.).show(ui, |ui| {
                let mut remove=None;
                for (i,(_, path, bytes,_,reason)) in self.preview.iter().enumerate() {
                    if ui.button("Снять").clicked(){remove=Some(i);}
                    ui.label(reason);
                    ui.colored_label(ACCENT, size(*bytes));
                    ui.label(path.display().to_string());
                }
                if let Some(i)=remove{let item=self.preview.remove(i); self.selected.remove(&item.1);}
            });
            ui.label("Использование окружений в других процессах не проверяется. Место освободится после опустошения корзины.");
            ui.horizontal(|ui| {
                if ui.button("Отмена").clicked() { self.preview.clear(); }
                else if !self.preview.is_empty() && action(ui, "Переместить в корзину") {
                    let items = std::mem::take(&mut self.preview);
                    self.cleaning = Some(thread::spawn(move || state::cleanup(items)));
                }
            });
        });
    }

    fn results(&mut self, ui: &mut Ui) {
        let Some(report) = &self.report else { return };
        ui.horizontal(|ui| {
            let changed = ui
                .add(
                    egui::TextEdit::singleline(&mut self.search)
                        .desired_width(245.)
                        .hint_text("Найти проект по пути"),
                )
                .changed();
            if changed {
                self.selected.clear();
                self.page = 0;
                self.filtered = None;
            }
            ui.label("Возраст папок");
            for days in [0, 30, 90, 180] {
                let label = if days == 0 {
                    "Все".into()
                } else {
                    format!("{days}+ дн.")
                };
                if ui.selectable_value(&mut self.age, days, label).changed() {
                    self.selected.clear();
                    self.page = 0;
                    self.filtered = None;
                }
            }
        });
        ui.horizontal(|ui| {
            for (i, label) in ["Все", "Проекты", "Окружения Python", "Кэши пакетов"]
                .iter()
                .enumerate()
            {
                if ui.selectable_value(&mut self.filter, i, *label).changed() {
                    self.selected.clear();
                    self.page = 0;
                    self.filtered = None;
                }
            }
            ui.weak("Возраст по изменениям файлов, не по запускам");
        });
        let projects = self.filtered.get_or_insert_with(|| {
            let query = self.search.to_lowercase();
            let mut list = Vec::new();
            for p in &report.projects {
                let kind = match p.kind {
                    "" => 1,
                    "Python venv" => 2,
                    _ => 3,
                };
                if self.filter != 0 && kind != self.filter {
                    continue;
                }
                let mut row = p.clone();
                let matches = query.is_empty()
                    || p.kind.to_lowercase().contains(&query)
                    || p.path.to_string_lossy().to_lowercase().contains(&query);
                row.items.retain(|(path, _)| {
                    (matches || path.to_string_lossy().to_lowercase().contains(&query))
                        && !devcleaner::cache::protected(path, &self.excluded)
                        && (self.age == 0
                            || p.modified.get(path).is_some_and(|t| {
                                t.elapsed().unwrap_or_default().as_secs() / 86400 >= self.age
                            }))
                });
                if !row.items.is_empty()
                    || (p.items.is_empty()
                        && matches
                        && self.age == 0
                        && p.kind.is_empty()
                        && !devcleaner::cache::protected(&p.path, &self.excluded))
                {
                    list.push(row);
                }
            }
            list.sort_by_cached_key(|p| std::cmp::Reverse(p.bytes()));
            list
        });
        let rows: Vec<_> = projects.iter().collect();
        charts::dashboard(ui, &rows);
        ui.horizontal_wrapped(|ui| {
            if ui.button("Выбрать рекомендованное").clicked() {
                self.selected.clear();
                for p in &rows {
                    for (path, _) in &p.items {
                        if risk(path, p.kind, report.stamps.get(path)).0 == 0 {
                            self.selected.insert(path.clone());
                        }
                    }
                }
            }
            ui.label(format!(
                "Найдено {}  •  В корзину за сеанс {}  •  Свободно на первом разделе {}",
                size(rows.iter().map(|p| p.bytes()).sum()),
                size(self.moved),
                self.free.map(size).unwrap_or_default()
            ));
            if ui.button("Открыть корзину").clicked() {
                if let Err(e) = state::open_trash() {
                    self.message = e.to_string()
                }
            }
        });
        ui.horizontal(|ui| {
            ui.strong(format!(
                "Группы  {} / {}",
                rows.len(),
                report.projects.len()
            ));
            ui.label(format!("Ошибок: {}", report.errors))
                .on_hover_text(format!(
                    "Ссылок: {}   Исключено: {}",
                    report.links, report.excluded
                ));
            if ui
                .button("Выбрать всё")
                .on_hover_text("Все подходящие папки на всех страницах")
                .clicked()
            {
                self.selected = rows
                    .iter()
                    .flat_map(|p| p.items.iter().map(|i| i.0.clone()))
                    .collect();
            }
            ui.label(format!("Выбрано {}", self.selected.len()));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let bytes = rows
                    .iter()
                    .flat_map(|p| &p.items)
                    .filter(|(path, _)| self.selected.contains(path))
                    .map(|i| i.1)
                    .sum();
                ui.add_enabled_ui(!self.selected.is_empty(), |ui| {
                    if action(ui, &format!("Очистить  •  {}", size(bytes))) {
                        for p in &rows {
                            for (path, n) in &p.items {
                                if self.selected.contains(path) {
                                    if let Some(stamp) = report.stamps.get(path) {
                                        let (level, reason) = risk(path, p.kind, Some(stamp));
                                        self.preview.push((
                                            p.path.clone(),
                                            path.clone(),
                                            *n,
                                            stamp.clone(),
                                            format!("{} • {}", LEVEL[level], reason),
                                        ));
                                    }
                                }
                            }
                        }
                    }
                    if ui.button("Сбросить").clicked() {
                        self.selected.clear();
                    }
                });
            });
        });
        ui.separator();
        if rows.is_empty() {
            ui.label("Проектов по этим условиям нет.");
        }
        const PAGE: usize = 60;
        let pages = rows.len().div_ceil(PAGE);
        if pages > 1 {
            ui.horizontal(|ui| {
                if ui
                    .add_enabled(self.page > 0, egui::Button::new("Назад"))
                    .clicked()
                {
                    self.page -= 1;
                }
                ui.label(format!("{} / {}", self.page + 1, pages));
                if ui
                    .add_enabled(self.page + 1 < pages, egui::Button::new("Далее"))
                    .clicked()
                {
                    self.page += 1;
                }
                ui.colored_label(
                    MUTED,
                    format!("Выбрано на всех страницах: {}", self.selected.len()),
                );
            });
        }
        egui::ScrollArea::vertical()
            .id_salt(self.page)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for (idx, p) in rows
                    .into_iter()
                    .enumerate()
                    .skip(self.page * PAGE)
                    .take(PAGE)
                {
                    let age = if p.kind.is_empty() {
                        p.days()
                            .map_or_else(|| "проект".into(), |d| format!("проект: {d} дн."))
                    } else {
                        p.kind.to_owned()
                    };
                    egui::Frame::new()
                        .fill(CARD)
                        .inner_margin(10)
                        .corner_radius(10.)
                        .show(ui, |ui| {
                            ui.set_min_width(ui.available_width());
                            let count = p
                                .items
                                .iter()
                                .filter(|i| self.selected.contains(&i.0))
                                .count();
                            let title_path = if p.items.len() == 1 && !p.kind.is_empty() {
                                &p.items[0].0
                            } else {
                                &p.path
                            };
                            let title = format!(
                                "{}    /    {}    /    Выбрано {}/{}     {}",
                                size(p.bytes()),
                                age,
                                count,
                                p.items.len(),
                                title_path.display()
                            );
                            egui::CollapsingHeader::new(RichText::new(title).size(15.))
                                .id_salt((&p.path, p.kind, idx))
                                .default_open(!p.items.is_empty() && report.projects.len() <= 5)
                                .show(ui, |ui| {
                                    if p.items.is_empty() {
                                        ui.weak("Нет каталогов для очистки");
                                    }
                                    for (path, bytes) in &p.items {
                                        let (level, reason) =
                                            risk(path, p.kind, report.stamps.get(path));
                                        ui.label(format!("{} риск • {}", LEVEL[level], reason));
                                        let mut checked = self.selected.contains(path);
                                        let name =
                                            path.strip_prefix(&p.path).unwrap_or(path).display();
                                        let days = p
                                            .modified
                                            .get(path)
                                            .map(|t| {
                                                format!(
                                                    "{} дн.",
                                                    t.elapsed().unwrap_or_default().as_secs()
                                                        / 86400
                                                )
                                            })
                                            .unwrap_or_default();
                                        if ui
                                            .checkbox(
                                                &mut checked,
                                                format!("{name}    {}    {days}", size(*bytes)),
                                            )
                                            .on_hover_text(path.display().to_string())
                                            .changed()
                                        {
                                            if checked {
                                                self.selected.insert(path.clone());
                                            } else {
                                                self.selected.remove(path);
                                            }
                                        }
                                    }
                                });
                        });
                }
            });
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        self.poll(ctx);
        egui::CentralPanel::default().frame(egui::Frame::new().fill(BG).inner_margin(22)).show(ctx, |ui| {
            ui.spacing_mut().item_spacing = egui::vec2(12., 10.);
            ui.spacing_mut().button_padding = egui::vec2(13., 9.);
            ui.horizontal(|ui| {
                ui.label(RichText::new("DevCleaner").size(24.).strong().color(ACCENT));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if let Some(job) = &self.job {
                        if ui.button("Остановить").clicked() { job.cancel.store(true, Ordering::Relaxed); }
                    } else if self.cleaning.is_some() {
                        ui.spinner();
                        ui.label("Перенос в корзину");
                    } else {
                        if ui.button("История").clicked() { self.show_history(); }
                        else if ui.button("Исключения").clicked() { self.exclusions_open = true; }
                        else if ui.button("Кэши пакетов").clicked() { self.start(Scope::Caches); }
                        else if action(ui, "Вся система") { self.start(Scope::System); }
                        else if ui.button("Выбрать папку").clicked() {
                            if let Some(path) = rfd::FileDialog::new().pick_folder() {
                                self.start(Scope::Folder(path));
                            }
                        } else if let Some(scope) = &self.scope {
                            if ui.button("Повторить").clicked() { self.start(scope.clone()); }
                        }
                    }
                });
            });
            ui.separator();
            if let Some(scope) = &self.scope {
                ui.colored_label(MUTED, match scope {
                    Scope::Folder(p) => p.display().to_string(),
                    Scope::Caches => "Кэши пакетов   /   npm, Yarn, pnpm, pip, Cargo, Gradle, Maven".into(),
                    Scope::System => "Вся система   /   Локальные диски без служебных каталогов".into(),
                });
            }
            if !self.message.is_empty() { ui.colored_label(Color32::LIGHT_YELLOW, &self.message); }
            if let Some(job) = &self.job {
                ui.vertical_centered(|ui| {
                    ui.add_space(110.);
                    ui.add(egui::Spinner::new().size(48.).color(ACCENT));
                    ui.heading("Ищем проекты");
                    ui.label(format!("Проверено объектов: {}", job.progress.load(Ordering::Relaxed)));
                });
            } else if self.report.is_none() {
                ui.vertical_centered(|ui| {
                    ui.add_space(60.);
                    let (r,_) = ui.allocate_exact_size(egui::vec2(160.,160.), egui::Sense::hover());
                    for (i,color) in [ACCENT,Color32::from_rgb(155,140,255),Color32::from_rgb(255,183,99)].into_iter().enumerate() {
                        let radius = 68. - i as f32 * 18.;
                        let points = (0..=96).map(|k| {
                            let a = -1.57 + k as f32 * (0.055 - i as f32*0.012);
                            r.center() + egui::vec2(a.cos(),a.sin()) * radius
                        }).collect();
                        ui.painter().add(egui::Shape::line(points,egui::Stroke::new(11.0_f32,color)));
                    }
                    ui.label(RichText::new("Сколько места занимают проекты?").size(27.).strong());
                    ui.colored_label(MUTED, "Выберите папку или проверьте локальные диски. Сканирование не меняет файлы.");
                    ui.add_space(12.);
                    if action(ui, "Сканировать всю систему") { self.start(Scope::System); }
                });
            } else {
                ui.add_enabled_ui(self.cleaning.is_none(), |ui| self.results(ui));
            }
        });
        self.preferences(ctx);
        self.confirm(ctx);
        if self.smoke && self.job.is_none() {
            let r = self.report.as_ref().expect("smoke scan");
            assert!(r
                .projects
                .iter()
                .any(|p| p.items.iter().any(|i| i.0.ends_with("dist"))));
            assert!(self.filtered.is_some());
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }
}

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1120., 790.])
            .with_min_inner_size([980., 710.]),
        ..Default::default()
    };
    eframe::run_native(
        "DevCleaner",
        options,
        Box::new(|cc| {
            let mut visuals = egui::Visuals::dark();
            visuals.selection.bg_fill = Color32::from_rgb(35, 91, 94);
            visuals.widgets.inactive.bg_fill = CARD;
            visuals.hyperlink_color = ACCENT;
            cc.egui_ctx.set_visuals(visuals);
            let mut app = App::default();
            if let Err(e) = state::trim_history() {
                app.message = format!("Журнал недоступен: {e}");
            }
            app.excluded = state::exclusions()?;
            if std::env::args().nth(1).as_deref() == Some("--smoke") {
                app.smoke = true;
                app.start(Scope::Folder(std::env::args_os().nth(2).unwrap().into()));
            }
            Ok(Box::new(app))
        }),
    )
}
