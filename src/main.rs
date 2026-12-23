#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]
mod charts;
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

const ACCENT: Color32 = Color32::from_rgb(77, 227, 192);
const CARD: Color32 = Color32::from_rgb(26, 34, 49);
const MUTED: Color32 = Color32::from_rgb(162, 178, 200);
const BG: Color32 = Color32::from_rgb(14, 20, 32);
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
        egui::Button::new(RichText::new(title).color(BG).strong())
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
            ui.horizontal_wrapped(|ui| {
                let mut changed = false;
                egui::ComboBox::from_id_salt("sort")
                    .selected_text(["По объёму", "По имени", "По дате"][self.sort])
                    .show_ui(ui, |ui| {
                        for (n, title) in ["По объёму", "По имени", "По дате"].iter().enumerate()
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
                if self.filter != 0 && kind != self.filter {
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
                    let category = match p.kind {
                        "" => charts::category(path),
                        "Python venv" => 0,
                        _ => 2,
                    };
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
        if self.tab == 0 {
            let selected = rows
                .iter()
                .flat_map(|p| &p.items)
                .filter(|i| self.selected.contains(&i.0))
                .map(|i| i.1)
                .sum();
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    RichText::new(size(rows.iter().map(|p| p.bytes()).sum()))
                        .size(34.)
                        .color(ACCENT),
                );
                ui.label(format!(
                    "найдено     /     {} групп     /     Выбрано {}",
                    rows.len(),
                    size(selected)
                ));
            });
            if let Some(jump) = charts::dashboard(ui, &rows) {
                self.navigate(1);
                match jump {
                    charts::Jump::Category(n) => self.criteria.category = Some(n),
                    charts::Jump::Project(p) => self.focus = Some(p),
                }
                return;
            }
        }

        ui.collapsing("Что выросло с прошлого раза?", |ui| {
            ui.label(&self.delta);
        });
        ui.weak("Логический размер. Жёсткие ссылки, сжатие и разреженные файлы влияют на занятое место.");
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
        ui.horizontal_wrapped(|ui| {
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
        self.page = self.page.min(pages.saturating_sub(1));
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
        ui.vertical(|ui| {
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
                            "{}      {}      {}      {}      {}/{}",
                            title_path.file_name().unwrap_or_default().to_string_lossy(),
                            size(p.bytes()),
                            p.stack,
                            age,
                            count,
                            p.items.len()
                        );
                        egui::CollapsingHeader::new(RichText::new(title).size(15.))
                            .id_salt((&p.path, p.kind, idx))
                            .open(if self.focus.is_some() {
                                Some(true)
                            } else {
                                None
                            })
                            .default_open(self.tab != 0 && idx == 0)
                            .show(ui, |ui| {
                                ui.label(p.path.display().to_string());
                                ui.horizontal_wrapped(|ui| {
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
                                if p.items.is_empty() {
                                    ui.weak("Нет каталогов для очистки");
                                }
                                for (path, bytes) in &p.items {
                                    let (level, reason) =
                                        risk(path, p.kind, report.stamps.get(path));
                                    ui.label(
                                        egui::RichText::new(format!(
                                            "{} риск • {}",
                                            LEVEL[level], reason
                                        ))
                                        .size(13.)
                                        .color(MUTED),
                                    );
                                    let mut checked = self.selected.contains(path);
                                    let name = path.strip_prefix(&p.path).unwrap_or(path).display();
                                    let days = p
                                        .modified
                                        .get(path)
                                        .map(|t| {
                                            chrono::DateTime::<chrono::Local>::from(*t)
                                                .format("%d.%m.%Y %H:%M")
                                                .to_string()
                                        })
                                        .unwrap_or_default();
                                    if ui.small_button("Исключить папку").clicked() {
                                        self.pending = Some(path.clone());
                                    }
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
        let narrow = ctx.screen_rect().width() < 920.;
        egui::SidePanel::left("sidebar")
            .resizable(false)
            .exact_width(if narrow { 116. } else { 174. })
            .frame(egui::Frame::new().fill(CARD).inner_margin(12))
            .show(ctx, |ui| {
                ui.add_space(12.);
                ui.label(
                    RichText::new("DevCleaner")
                        .size(if narrow { 16. } else { 23. })
                        .color(ACCENT)
                        .strong(),
                );
                ui.add_space(35.);
                ui.add_enabled_ui(self.job.is_none() && self.cleaning.is_none(), |ui| {
                    for (idx, title) in
                        ["Обзор", "Проекты", "Кэши", "История", "Настройки", "Docker"]
                            .iter()
                            .enumerate()
                    {
                        let active = idx == self.tab;
                        let label = RichText::new(*title).size(15.).color(if active {
                            ACCENT
                        } else {
                            Color32::from_gray(215)
                        });
                        if ui
                            .add_sized(
                                [ui.available_width(), 42.],
                                egui::Button::new(label)
                                    .fill(if active {
                                        Color32::from_rgb(31, 67, 68)
                                    } else {
                                        CARD
                                    })
                                    .corner_radius(9.),
                            )
                            .clicked()
                        {
                            match idx {
                                5 => {
                                    self.tab = 5;
                                    self.docker.refresh();
                                }
                                3 => self.show_history(),
                                4 => self.exclusions_open = true,
                                2 if self.report.is_none()
                                    || matches!(
                                        self.scope,
                                        Some(Scope::Folder(_) | Scope::Set(..))
                                    ) =>
                                {
                                    self.start(Scope::Caches)
                                }
                                _ => self.navigate(idx),
                            }
                        }
                        ui.add_space(4.);
                    }
                    if ui.button("Наборы папок").clicked() {
                        self.sets_open = true;
                    }
                });
                ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
                    ui.weak(concat!("v", env!("CARGO_PKG_VERSION")));
                });
            });
        egui::CentralPanel::default().frame(egui::Frame::new().fill(BG).inner_margin(22)).show(ctx, |ui| {
            ui.spacing_mut().item_spacing = egui::vec2(12., 10.);
            ui.spacing_mut().button_padding = egui::vec2(13., 9.);
            if self.tab==5{self.docker.render(ui);return;}
            ui.horizontal(|ui| {
                ui.label(RichText::new(["Обзор","Проекты","Кэши"][self.tab]).size(25.).strong());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if let Some(job) = &self.job {
                        if ui.button("Остановить").clicked() { job.cancel.store(true, Ordering::Relaxed); }
                    } else if self.cleaning.is_some() {
                        ui.spinner();
                        ui.label("Перенос в корзину");
                    } else {
                        if !narrow && ui.button("Кэши пакетов").clicked() { self.start(Scope::Caches); }
                        else if action(ui, "Вся система") { self.start(Scope::System); }
                        else if ui.button("Выбрать папку").clicked() {
                            if let Some(path) = rfd::FileDialog::new().pick_folder() {
                                self.start(Scope::Folder(path));
                            }
                        } else if let Some(scope) = self.scope.as_ref().filter(|_|!narrow) {
                            if ui.button("Повторить").clicked() { self.start(scope.clone()); }
                        }
                    }
                });
            });
            ui.separator();
            if let Some(scope) = &self.scope {
                ui.colored_label(MUTED, match scope {
                    Scope::Set(name,paths)=>format!("{name}  /  {} папок",paths.len()),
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
                    ui.label(job.current.lock().unwrap().display().to_string());
                    ui.label(format!("Проверено объектов: {}", job.progress.load(Ordering::Relaxed)));
                    let partial=job.partial.lock().unwrap();
                    ui.label(format!("Предварительно найдено: {}",partial.len()));
                    for (p,n) in partial.iter().take(6){ui.label(format!("{}    {}",size(*n),p.display()));}
                });
            } else if !self.incomplete.is_empty(){
                egui::ScrollArea::vertical().show(ui,|ui|{for (p,n) in &self.incomplete{ui.label(format!("{}    {}",size(*n),p.display()));}});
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
                egui::ScrollArea::vertical().id_salt((self.tab,self.page)).auto_shrink([false,false]).show(ui,|ui|{ui.add_enabled_ui(self.cleaning.is_none(), |ui| self.results(ui));});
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
            let mut visuals = egui::Visuals::dark();
            visuals.selection.bg_fill = Color32::from_rgb(35, 91, 94);
            visuals.widgets.inactive.bg_fill = Color32::from_rgb(44, 59, 78);
            visuals.widgets.inactive.weak_bg_fill = Color32::from_rgb(42, 54, 71);
            visuals.widgets.inactive.bg_stroke = egui::Stroke::new(1.0_f32, MUTED);
            visuals.widgets.inactive.fg_stroke.color = Color32::from_rgb(221, 230, 242);
            visuals.hyperlink_color = ACCENT;
            cc.egui_ctx.set_visuals(visuals);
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
