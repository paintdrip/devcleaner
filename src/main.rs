#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]
mod charts;
mod studio;
use studio::*;
mod docker_panel;
mod state;

use devcleaner::{size, validate, Report};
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

const ACCENT: Color32 = Color32::from_rgb(92, 231, 193);
const CARD: Color32 = Color32::from_rgb(27, 34, 44);
const MUTED: Color32 = Color32::from_rgb(156, 171, 190);
const BG: Color32 = Color32::from_rgb(15, 20, 28);
use devcleaner::safety::{risk, Stamp};
const LEVEL: [&str; 3] = ["Низкий", "Средний", "Высокий"];
type Item = (PathBuf, PathBuf, u64, Stamp, String);

#[derive(Clone, Debug)]
enum Scope {
    Set(String, Vec<PathBuf>),
    Folder(PathBuf),
    System,
    Caches,
}

type Partial = Arc<std::sync::Mutex<std::collections::BTreeMap<PathBuf, u64>>>;
struct Job {
    handle: JoinHandle<io::Result<Report>>,
    cancel: Arc<AtomicBool>,
    partial: Partial,
    current: Arc<std::sync::Mutex<PathBuf>>,
    progress: Arc<AtomicUsize>,
}

#[derive(Default)]
struct App {
    docker: docker_panel::Panel,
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
    sets_open: bool,
    sets: state::Sets,
    set_name: String,
    delta: String,
    incomplete: Vec<(PathBuf, u64)>,
    tab: usize,
    focus: Option<PathBuf>,
    criteria: devcleaner::view::Filter,
    sort: usize,
    pending: Option<PathBuf>,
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
        egui::Button::new(studio::title(ui, title, 14.).color(BG))
            .fill(ACCENT)
            .corner_radius(8.),
    )
    .clicked()
}

impl App {
    fn start(&mut self, scope: Scope) {
        self.tab = if matches!(&scope, Scope::Caches) {
            2
        } else {
            0
        };
        self.focus = None;
        self.criteria = Default::default();
        self.scope = Some(scope.clone());
        self.report = None;
        self.filtered = None;
        self.filter = if self.tab == 2 { 3 } else { 0 };
        self.message.clear();
        self.incomplete.clear();
        self.delta.clear();
        self.sets_open = false;
        self.exclusions_open = false;
        self.selected.clear();
        self.search.clear();
        self.age = 0;
        self.page = 0;
        let cancel = Arc::new(AtomicBool::new(false));
        let progress = Arc::new(AtomicUsize::new(0));
        let (stop, count) = (cancel.clone(), progress.clone());
        let current = Arc::new(std::sync::Mutex::new(PathBuf::new()));
        let path = current.clone();
        let partial = Partial::default();
        let data = partial.clone();
        let skip = self.excluded.clone();
        let handle = thread::spawn(move || {
            let update = |n| count.store(n, Ordering::Relaxed);
            let roots = match &scope {
                Scope::Folder(p) => vec![p.clone()],
                Scope::Set(_, paths) => paths.clone(),
                _ => vec![],
            };
            devcleaner::workspace(
                roots,
                matches!(scope, Scope::System),
                matches!(scope, Scope::System | Scope::Caches),
                &skip,
                &stop,
                update,
                |p| path.lock().unwrap().clone_from(&p.to_path_buf()),
                |p, n| {
                    data.lock().unwrap().insert(p.to_owned(), n);
                },
            )
        });
        self.job = Some(Job {
            handle,
            cancel,
            progress,
            current,
            partial,
        });
    }

    fn poll(&mut self, ctx: &egui::Context) {
        if self
            .job
            .as_ref()
            .is_some_and(|job| job.handle.is_finished())
        {
            let job = self.job.take().unwrap();
            match job.handle.join() {
                Ok(Ok(_)) if job.cancel.load(Ordering::Relaxed) => {
                    self.message = "Незавершённый отчёт. Очистка отключена".into();
                    self.incomplete = job
                        .partial
                        .lock()
                        .unwrap()
                        .iter()
                        .map(|(p, n)| (p.clone(), *n))
                        .collect();
                }
                Ok(Ok(report)) => {
                    self.free = report
                        .projects
                        .first()
                        .and_then(|p| fs2::available_space(&p.path).ok());
                    if report.errors == 0 {
                        self.delta =
                            state::compare(self.scope.as_ref().unwrap(), &self.excluded, &report)
                                .unwrap_or_else(|e| e.to_string());
                    } else {
                        self.delta = "Ошибки чтения. Снимок не сохранён".into()
                    }
                    self.report = Some(report);
                }
                Ok(Err(e)) if e.kind() == io::ErrorKind::Interrupted => {
                    self.message = "Незавершённый отчёт. Очистка отключена".into();
                    self.incomplete = job
                        .partial
                        .lock()
                        .unwrap()
                        .iter()
                        .map(|(p, n)| (p.clone(), *n))
                        .collect();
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

    fn reset_filter(&mut self) {
        self.filtered = None;
        self.page = 0;
        self.selected.clear();
    }
    fn navigate(&mut self, tab: usize) {
        self.tab = tab;
        self.search.clear();
        self.age = 0;
        self.focus = None;
        self.criteria = Default::default();
        self.filter = if tab == 2 { 3 } else { 0 };
        self.reset_filter();
    }
    fn results(&mut self, ui: &mut Ui) {
        if self.tab != 0 {
            tile().show(ui, |ui| {
                ui.spacing_mut().interact_size.y = 37.;
                ui.set_min_width(ui.available_width());
                ui.horizontal_wrapped(|ui| {
                    let mut changed = false;
                    egui::ComboBox::from_id_salt("sort")
                        .selected_text(["По объёму", "По имени", "По дате"][self.sort])
                        .show_ui(ui, |ui| {
                            for (n, title) in
                                ["По объёму", "По имени", "По дате"].iter().enumerate()
                            {
                                changed |= ui.selectable_value(&mut self.sort, n, *title).changed();
                            }
                        });
                    egui::ComboBox::from_id_salt("risk")
                        .selected_text(self.criteria.risk.map(|n| LEVEL[n]).unwrap_or("Любой риск"))
                        .show_ui(ui, |ui| {
                            changed |= ui
                                .selectable_value(&mut self.criteria.risk, None, "Любой риск")
                                .changed();
                            for (n, title) in LEVEL.iter().enumerate() {
                                changed |= ui
                                    .selectable_value(&mut self.criteria.risk, Some(n), *title)
                                    .changed();
                            }
                        });
                    ui.label("От");
                    let mut mb = self.criteria.minimum / 1048576;
                    if ui
                        .add(
                            egui::DragValue::new(&mut mb)
                                .range(0..=1000000)
                                .suffix(" MiB"),
                        )
                        .changed()
                    {
                        self.criteria.minimum = mb * 1048576;
                        changed = true
                    }
                    if ui.button("Сброс фильтров").clicked() {
                        self.navigate(self.tab);
                    }
                    if changed {
                        self.reset_filter()
                    }
                });
                ui.horizontal_wrapped(|ui| {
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
                ui.horizontal_wrapped(|ui| {
                    if self.tab == 2 {
                        return;
                    }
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
                    if let Some(i) = self.criteria.category {
                        ui.colored_label(ACCENT, ["Зависимости", "Сборки", "Кэш"][i]);
                    }
                });
            });
        }
        let Some(report) = &self.report else { return };
        let projects = self.filtered.get_or_insert_with(|| {
            let query = self.search.to_lowercase();
            let mut list = Vec::new();
            for p in &report.projects {
                let kind = match p.kind {
                    "" => 1,
                    "Python venv" => 2,
                    _ => 3,
                };
                let filter = if self.tab == 2 { 3 } else { self.filter };
                if filter != 0 && kind != filter {
                    continue;
                }
                if self
                    .focus
                    .as_ref()
                    .is_some_and(|v| v != charts::identity(p))
                {
                    continue;
                }
                let mut row = p.clone();
                let matches = query.is_empty()
                    || p.kind.to_lowercase().contains(&query)
                    || p.path.to_string_lossy().to_lowercase().contains(&query);
                row.items.retain(|(path, bytes)| {
                    let category = charts::group(p, path);
                    self.criteria.accept(
                        category,
                        *bytes,
                        risk(path, p.kind, report.stamps.get(path)).0,
                        devcleaner::cache::protected(path, &self.excluded),
                    ) && (matches || path.to_string_lossy().to_lowercase().contains(&query))
                        && (self.age == 0
                            || p.modified.get(path).is_some_and(|t| {
                                t.elapsed().unwrap_or_default().as_secs() / 86400 >= self.age
                            }))
                });
                row.items.sort_by_key(|i| std::cmp::Reverse(i.1));
                if !row.items.is_empty() {
                    list.push(row);
                }
            }
            list.sort_by_cached_key(|p| std::cmp::Reverse(p.bytes()));
            if self.tab != 0 {
                match self.sort {
                    1 => list.sort_by_key(|p| p.path.clone()),
                    2 => list.sort_by_key(|p| std::cmp::Reverse(p.latest)),
                    _ => (),
                }
            }
            list
        });
        let rows: Vec<_> = projects.iter().collect();
        let total = rows.iter().map(|p| p.bytes()).sum();
        if self.tab == 0 {
            if let Some(jump) = charts::dashboard(ui, &rows) {
                self.navigate(1);
                match jump {
                    charts::Jump::Category(n) => self.criteria.category = Some(n),
                    charts::Jump::Project(p) => self.focus = Some(p),
                }
                return;
            }
        }
        ui.add_space(3.);
        ui.horizontal_wrapped(|ui|{
            ui.set_row_height(37.);
            ui.label(title(ui,if self.tab==2{"Кэши пакетов"}else{"Результаты"},19.));
            ui.colored_label(MUTED,format!("{}  /  {}",rows.len(),size(total)));
            if report.errors>0{ui.colored_label(GOLD,format!("Ошибок: {}",report.errors));}
            ui.menu_button("Подробнее",|ui|{
                ui.set_max_width(380.);
                ui.label(format!("Проверено: {}   Ссылок: {}   Исключено: {}",report.visited,report.links,report.excluded));
                ui.label("Логический размер. Жёсткие ссылки, сжатие и разреженные файлы влияют на занятое место.");
                ui.separator();ui.strong("Что выросло с прошлого раза?");ui.label(&self.delta);
            });
            if ui.button("Рекомендованные").on_hover_text("Выбрать рекомендованное на всех страницах").clicked(){
                self.selected.clear();
                for p in &rows{for (path,_) in &p.items{
                    if risk(path,p.kind,report.stamps.get(path)).0==0{self.selected.insert(path.clone());}
                }}
                if self.selected.is_empty(){self.message="Нет папок с низким риском. Проверьте содержимое вручную.".into();}
            }
            if ui.button("Выбрать всё").on_hover_text("Все подходящие папки на всех страницах").clicked(){
                self.selected=rows.iter().flat_map(|p|p.items.iter().map(|i|i.0.clone())).collect();
            }
        });
        if rows.is_empty() {
            ui.label("Нет подходящих папок. Проверьте фильтры и исключения.");
        }
        const PAGE: usize = 60;
        let pages = rows.len().div_ceil(PAGE);
        self.page = self.page.min(pages.saturating_sub(1));
        if pages > 1 {
            ui.horizontal_wrapped(|ui| {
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
            });
        }
        if !rows.is_empty() {
            egui::Frame::new()
                .fill(CARD)
                .inner_margin(9)
                .corner_radius(15.)
                .stroke(egui::Stroke::new(1.0_f32, EDGE))
                .show(ui, |ui| {
                    ui.set_min_width(ui.available_width());
                    ui.spacing_mut().item_spacing.y = 2.;
                    for (idx, p) in rows.iter().enumerate().skip(self.page * PAGE).take(PAGE) {
                        let count = p
                            .items
                            .iter()
                            .filter(|i| self.selected.contains(&i.0))
                            .count();
                        let id = ui.make_persistent_id((
                            "project",
                            &p.path,
                            p.kind,
                            charts::identity(p),
                            &self.focus,
                        ));
                        let mut open = ui
                            .data(|d| d.get_temp::<bool>(id))
                            .unwrap_or(self.focus.is_some() || self.tab != 0 && idx == 0);
                        if project_row(ui, p, count, open) {
                            open = !open;
                            ui.data_mut(|d| d.insert_temp(id, open));
                        }
                        if open {
                            egui::Frame::new()
                                .inner_margin(14)
                                .corner_radius(10.)
                                .fill(SIDE)
                                .show(ui, |ui| {
                                    ui.spacing_mut().item_spacing.y = 9.;
                                    ui.set_min_width(ui.available_width());
                                    ui.horizontal_wrapped(|ui| {
                                        ui.set_row_height(37.);
                                        ui.label(
                                            title(
                                                ui,
                                                if p.kind.is_empty() { &p.stack } else { p.kind },
                                                14.,
                                            )
                                            .color(ACCENT),
                                        );
                                        if ui.button("Открыть папку").clicked() {
                                            let cmd = if cfg!(windows) {
                                                "explorer.exe"
                                            } else {
                                                "xdg-open"
                                            };
                                            if let Err(e) =
                                                std::process::Command::new(cmd).arg(&p.path).spawn()
                                            {
                                                self.message = e.to_string()
                                            }
                                        }
                                        if ui.button("Исключить проект").clicked() {
                                            self.pending = Some(p.path.clone());
                                        }
                                    });
                                    ui.colored_label(MUTED, p.path.display().to_string());
                                    for (path, n) in &p.items {
                                        let (level, reason) =
                                            risk(path, p.kind, report.stamps.get(path));
                                        let clr =
                                            [ACCENT, GOLD, Color32::from_rgb(255, 144, 139)][level];
                                        let mut checked = self.selected.contains(path);
                                        let name =
                                            path.strip_prefix(&p.path).unwrap_or(path).display();
                                        let date = p
                                            .modified
                                            .get(path)
                                            .map(|t| {
                                                chrono::DateTime::<chrono::Local>::from(*t)
                                                    .format("%d.%m.%Y %H:%M")
                                                    .to_string()
                                            })
                                            .unwrap_or_default();
                                        ui.separator();
                                        ui.horizontal_wrapped(|ui| {
                                            if ui
                                                .scope(|ui| {
                                                    let w = &mut ui.visuals_mut().widgets.inactive;
                                                    w.bg_stroke = egui::Stroke::new(1.0_f32, MUTED);
                                                    w.corner_radius = 4.into();
                                                    ui.checkbox(
                                                        &mut checked,
                                                        title(ui, name.to_string(), 14.),
                                                    )
                                                    .on_hover_text(path.display().to_string())
                                                    .changed()
                                                })
                                                .inner
                                            {
                                                if checked {
                                                    self.selected.insert(path.clone());
                                                } else {
                                                    self.selected.remove(path);
                                                }
                                            }
                                            ui.label(title(ui, size(*n), 14.));
                                            ui.colored_label(MUTED, date);
                                            ui.colored_label(clr, format!("{} риск", LEVEL[level]));
                                            if ui
                                                .small_button("Исключить")
                                                .on_hover_text("Исключить эту папку")
                                                .clicked()
                                            {
                                                self.pending = Some(path.clone());
                                            }
                                        });
                                        ui.label(RichText::new(reason).size(13.).color(MUTED));
                                    }
                                });
                        }
                    }
                });
        }
    }

    fn selection_bar(&mut self, ctx: &egui::Context) {
        let Some(report) = &self.report else { return };
        if self.tab == 5 {
            return;
        }
        egui::TopBottomPanel::bottom("selection")
            .frame(egui::Frame::new().fill(SIDE).inner_margin(15))
            .show(ctx, |ui| {
                ui.add_enabled_ui(self.cleaning.is_none(), |ui| {
                    let bytes = report
                        .projects
                        .iter()
                        .flat_map(|p| &p.items)
                        .filter(|i| self.selected.contains(&i.0))
                        .map(|i| i.1)
                        .sum();
                    ui.horizontal_wrapped(|ui| {
                        ui.add_space(10.);
                        ui.colored_label(MUTED, format!("Выбрано папок: {}", self.selected.len()));
                        ui.label(title(ui, size(bytes), 17.).color(ACCENT));
                        if !self.selected.is_empty() && ui.button("Снять выбор").clicked()
                        {
                            self.selected.clear();
                        }
                        let remaining = ui.available_rect_before_wrap().width();
                        if remaining > 210. {
                            ui.add_space(remaining - 202.);
                        }
                        ui.add_enabled_ui(!self.selected.is_empty(), |ui| {
                            if action(ui, "Проверить и очистить") {
                                for p in &report.projects {
                                    for (path, n) in &p.items {
                                        if self.selected.contains(path) {
                                            if let Some(stamp) = report.stamps.get(path) {
                                                let (level, reason) =
                                                    risk(path, p.kind, Some(stamp));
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
                        });
                    });
                });
            });
    }
}
impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        self.poll(ctx);
        if let Some(path) = self.pending.take() {
            let mut list = self.excluded.clone();
            list.push(path);
            match state::save(&list) {
                Ok(()) => {
                    self.excluded = list;
                    self.reset_filter()
                }
                Err(e) => self.message = e.to_string(),
            }
        }
        let short = ctx.screen_rect().height() < 570.;
        let narrow = ctx.screen_rect().width() < 985.;
        let landing = self.job.is_none()
            && self.report.is_none()
            && self.incomplete.is_empty()
            && self.tab != 5;
        egui::SidePanel::left("sidebar")
            .resizable(false)
            .exact_width(if narrow { 66. } else { 202. })
            .frame(egui::Frame::new().fill(SIDE).inner_margin(13))
            .show(ctx, |ui| {
                let (r, _) = ui.allocate_exact_size(
                    egui::vec2(ui.available_width(), if short { 38. } else { 60. }),
                    egui::Sense::hover(),
                );
                mark(
                    ui.painter(),
                    if narrow {
                        r.center()
                    } else {
                        r.left_center() + egui::vec2(23., 0.)
                    },
                    1.06,
                );
                if !narrow {
                    ui.painter().text(
                        r.left_center() + egui::vec2(46., 0.),
                        egui::Align2::LEFT_CENTER,
                        "DevCleaner",
                        font(ui, 21.),
                        INK,
                    );
                }
                ui.add_space(if short { 3. } else { 19. });
                ui.add_enabled_ui(self.job.is_none() && self.cleaning.is_none(), |ui| {
                    ui.spacing_mut().item_spacing.y = 5.;
                    for (idx, label) in [
                        (0, "Обзор"),
                        (1, "Проекты"),
                        (2, "Кэши"),
                        (5, "Docker"),
                        (6, "Наборы папок"),
                        (3, "История"),
                        (4, "Настройки"),
                    ] {
                        if idx == 6 && !short {
                            ui.add_space(12.);
                            ui.separator();
                            ui.add_space(12.);
                        }
                        if nav(ui, idx, label, self.tab == idx, narrow) {
                            match idx {
                                6 => self.sets_open = true,
                                3 => self.show_history(),
                                4 => self.exclusions_open = true,
                                5 => {
                                    self.tab = 5;
                                    self.docker.refresh();
                                }
                                2 if self.report.is_none()
                                    || matches!(
                                        self.scope,
                                        Some(Scope::Folder(_) | Scope::Set(..))
                                    ) =>
                                {
                                    self.start(Scope::Caches)
                                }
                                1 if self.report.is_none() => {
                                    if let Some(path) = rfd::FileDialog::new().pick_folder() {
                                        self.start(Scope::Folder(path));
                                        self.tab = 1;
                                    }
                                }
                                _ => self.navigate(idx),
                            }
                        }
                    }
                });
                if ui.available_height() > 44. {
                    ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
                        if !narrow && !short {
                            ui.label(
                                RichText::new(concat!(
                                    "   DevCleaner   ",
                                    env!("CARGO_PKG_VERSION")
                                ))
                                .size(12.)
                                .color(MUTED),
                            );
                        }
                        if nav(ui, 7, "Корзина", false, narrow) {
                            if let Err(e) = state::open_trash() {
                                self.message = e.to_string()
                            }
                        }
                        if !narrow && ui.available_height() > 105. && self.report.is_some() {
                            ui.separator();
                            ui.colored_label(MUTED, format!("В корзину: {}", size(self.moved)));
                            if let Some(n) = self.free {
                                ui.label(title(ui, size(n), 19.));
                                ui.colored_label(MUTED, "Свободно на разделе")
                                    .on_hover_text("Раздел первого результата сканирования");
                            }
                        }
                    });
                }
            });
        self.selection_bar(ctx);
        egui::CentralPanel::default()
            .frame(
                egui::Frame::new()
                    .fill(BG)
                    .inner_margin(if narrow { 14 } else { 26 }),
            )
            .show(ctx, |ui| {
                ui.spacing_mut().item_spacing = egui::vec2(11., 12.);
                if self.tab == 5 {
                    self.docker.render(ui);
                    return;
                }
                if !landing {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(title(
                            ui,
                            ["Обзор", "Проекты", "Кэши"][self.tab],
                            if narrow { 23. } else { 29. },
                        ));
                        let remaining = ui.available_rect_before_wrap().width();
                        if remaining > 403. {
                            ui.add_space(remaining - 386.);
                        }
                        if let Some(job) = &self.job {
                            if ui.button("Остановить").clicked() {
                                job.cancel.store(true, Ordering::Relaxed);
                            }
                        } else if self.cleaning.is_some() {
                            ui.spinner();
                            ui.label("Перенос в корзину");
                        } else {
                            if let Some(scope) = self.scope.as_ref() {
                                if ui.button("Повторить").clicked() {
                                    self.start(scope.clone());
                                }
                            }
                            if ui.button("Выбрать папку").clicked() {
                                if let Some(path) = rfd::FileDialog::new().pick_folder() {
                                    self.start(Scope::Folder(path));
                                }
                            }
                            if action(ui, "Вся система") {
                                self.start(Scope::System);
                            }
                        }
                    });
                    if let Some(scope) = &self.scope {
                        let text = match scope {
                            Scope::Set(name, paths) => format!("{name}  /  {} папок", paths.len()),
                            Scope::Folder(p) => p.display().to_string(),
                            Scope::Caches => "Кэши пакетов текущего пользователя".into(),
                            Scope::System => "Локальные диски без служебных каталогов".into(),
                        };
                        ui.add(egui::Label::new(RichText::new(&text).color(MUTED)).truncate())
                            .on_hover_text(&text);
                    }
                    ui.add_space(3.);
                }
                if !self.message.is_empty() {
                    ui.colored_label(Color32::LIGHT_YELLOW, &self.message);
                }
                if let Some(job) = &self.job {
                    ui.vertical_centered(|ui| {
                        ui.add_space(110.);
                        ui.add(egui::Spinner::new().size(48.).color(ACCENT));
                        ui.heading("Ищем проекты");
                        ui.label(job.current.lock().unwrap().display().to_string());
                        ui.label(format!(
                            "Проверено объектов: {}",
                            job.progress.load(Ordering::Relaxed)
                        ));
                        let partial = job.partial.lock().unwrap();
                        ui.label(format!("Предварительно найдено: {}", partial.len()));
                        for (p, n) in partial.iter().take(6) {
                            ui.label(format!("{}    {}", size(*n), p.display()));
                        }
                    });
                } else if !self.incomplete.is_empty() {
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        for (p, n) in &self.incomplete {
                            ui.label(format!("{}    {}", size(*n), p.display()));
                        }
                    });
                } else if self.report.is_none() {
                    egui::ScrollArea::vertical().show(ui, |ui| {
                        ui.add_space(((ui.available_height() - 498.) * 0.43).max(0.));
                        welcome(ui);
                        ui.vertical_centered(|ui| {
                            ui.label(title(
                                ui,
                                "Где хранятся ваши проекты?",
                                if narrow { 26. } else { 34. },
                            ));
                            ui.label(
                                RichText::new("Проверьте размер зависимостей, сборок и кэшей.")
                                    .size(16.)
                                    .color(MUTED),
                            );
                            ui.add_space(11.);
                            ui.horizontal(|ui| {
                                ui.add_space(((ui.available_width() - 391.) * 0.5).max(0.));
                                if ui
                                    .add_sized(
                                        [182., 46.],
                                        egui::Button::new(
                                            title(ui, "Выбрать папку", 15.).color(BG),
                                        )
                                        .fill(ACCENT),
                                    )
                                    .clicked()
                                {
                                    if let Some(path) = rfd::FileDialog::new().pick_folder() {
                                        self.start(Scope::Folder(path));
                                    }
                                }
                                if ui
                                    .add_sized(
                                        [198., 46.],
                                        egui::Button::new("Проверить все диски"),
                                    )
                                    .clicked()
                                {
                                    self.start(Scope::System);
                                }
                            });
                            ui.add_space(16.);
                            ui.colored_label(MUTED, "Сканирование не меняет файлы");
                        });
                    });
                } else {
                    egui::ScrollArea::vertical()
                        .id_salt((self.tab, self.page))
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            ui.add_enabled_ui(self.cleaning.is_none(), |ui| self.results(ui));
                        });
                }
            });
        if self.sets_open
            && self.cleaning.is_none()
            && self.preview.is_empty()
            && self.job.is_none()
        {
            self.workspaces(ctx);
        }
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

#[cfg(test)]
mod interface_tests {
    use super::*;
    #[test]
    fn cache_tab_never_selects_project_folders() {
        let ctx = egui::Context::default();
        let mut app = App {
            report: Some(scan_fixture()),
            scope: Some(Scope::System),
            ..Default::default()
        };
        assert!(!app.report.as_ref().unwrap().projects.is_empty());
        app.navigate(2);
        // A stale type filter must never broaden the cache-only selection.
        app.filter = 0;
        let _ = ctx.run(Default::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| app.results(ui));
        });
        assert!(app.filtered.as_ref().unwrap().is_empty());
    }
    #[test]
    fn selection_bar_leaves_room_for_the_list() {
        for width in [680., 1200.] {
            let ctx = egui::Context::default();
            studio::theme(&ctx);
            let mut app = App {
                report: Some(scan_fixture()),
                ..Default::default()
            };
            for selected in [false, true] {
                if selected {
                    app.selected.extend(
                        app.report
                            .as_ref()
                            .unwrap()
                            .projects
                            .iter()
                            .flat_map(|p| p.items.iter().map(|(path, _)| path.clone())),
                    );
                }
                let input = egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(width, 480.),
                    )),
                    ..Default::default()
                };
                let _ = ctx.run(input, |ctx| {
                    egui::SidePanel::left("sidebar")
                        .exact_width(if width < 985. { 66. } else { 202. })
                        .show(ctx, |_| {});
                    app.selection_bar(ctx);
                    assert!(ctx.available_rect().height() > 365.);
                });
            }
        }
    }
    #[test]
    fn keyboard_and_scaled_layout() {
        for scale in [1.25, 1.5] {
            let ctx = egui::Context::default();
            ctx.set_pixels_per_point(scale);
            let mut app = App::default();
            app.report = Some(scan_fixture());
            let mut focused = false;
            for step in 0..3 {
                let mut input = egui::RawInput {
                    screen_rect: Some(egui::Rect::from_min_size(
                        egui::Pos2::ZERO,
                        egui::vec2(1020. / scale, 720. / scale),
                    )),
                    ..Default::default()
                };
                if step > 0 {
                    input.events.push(egui::Event::Key {
                        key: egui::Key::Tab,
                        physical_key: None,
                        pressed: true,
                        repeat: false,
                        modifiers: Default::default(),
                    });
                }
                let _ = ctx.run(input, |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        egui::ScrollArea::vertical().show(ui, |ui| app.results(ui));
                    });
                });
                focused |= ctx.memory(|m| m.focused().is_some());
                app.navigate(1);
            }
            assert!(focused);
        }
    }
    fn scan_fixture() -> Report {
        devcleaner::scan(
            std::path::Path::new("tests/fixtures"),
            &AtomicBool::new(false),
            |_| {},
        )
        .unwrap()
    }
}

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1200., 820.])
            .with_min_inner_size([680., 480.]),
        ..Default::default()
    };
    eframe::run_native(
        "DevCleaner",
        options,
        Box::new(|cc| {
            studio::theme(&cc.egui_ctx);
            let mut app = App::default();
            if let Err(e) = state::trim_history() {
                app.message = format!("Журнал недоступен: {e}");
            }
            app.excluded = state::exclusions()?;
            app.sets = state::sets()?;
            if std::env::args().nth(1).as_deref() == Some("--demo") {
                app.start(Scope::Folder(std::env::args_os().nth(2).unwrap().into()));
                app.navigate(if std::env::args().nth(3).as_deref() == Some("1") {
                    1
                } else {
                    0
                });
            }
            if std::env::args().nth(1).as_deref() == Some("--smoke") {
                app.smoke = true;
                app.start(Scope::Folder(std::env::args_os().nth(2).unwrap().into()));
            }
            Ok(Box::new(app))
        }),
    )
}
