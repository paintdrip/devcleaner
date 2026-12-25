#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]
use crate::i18n::tr;
#[macro_use]
mod i18n;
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
use devcleaner::safety::{metadata_risk, Stamp};
use devcleaner::snapshots::{compare_versions, ChangeKind, History, StoredSnapshot};
use devcleaner::volumes::{self, Volume};
const LEVEL: [&str; 3] = ["Низкий", "Средний", "Высокий"];
type Item = (PathBuf, PathBuf, u64, Stamp, String);
type Preparation = JoinHandle<(Vec<Item>, Vec<String>)>;
type Candidate = (
    PathBuf,
    PathBuf,
    u64,
    devcleaner::safety::MetadataStamp,
    &'static str,
);
fn launch_preparation(
    work: Vec<Candidate>,
    denied: Vec<PathBuf>,
    recommended: bool,
) -> Preparation {
    let english = i18n::english();
    thread::spawn(move || {
        i18n::set_english(english);
        state::prepare_candidates(work, &denied, state::exclusions, recommended)
    })
}
fn selectable(report: &Report, path: &std::path::Path, demo: bool) -> bool {
    !demo && report.metadata.contains_key(path) && !report.blocked.contains_key(path)
}
fn select_all_eligible(
    rows: &[&devcleaner::Project],
    report: &Report,
    demo: bool,
) -> HashSet<PathBuf> {
    rows.iter()
        .flat_map(|p| p.items.iter())
        .filter(|(path, _)| selectable(report, path, demo))
        .map(|(path, _)| path.clone())
        .collect()
}
fn item_risk<'a>(report: &'a Report, path: &std::path::Path, kind: &str) -> (usize, &'a str) {
    if let Some(reason) = report.blocked.get(path) {
        (2, reason)
    } else {
        metadata_risk(path, kind, report.metadata.get(path))
    }
}
fn bytes_option(n: Option<u64>) -> String {
    n.map(size)
        .unwrap_or_else(|| i18n::tr("Неизвестно").to_owned())
}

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
    volumes: Vec<Volume>,
    preparing: Option<Preparation>,
    demo: bool,
    snapshots: History,
    snapshots_open: bool,
    from_snapshot: usize,
    to_snapshot: usize,
    history_open: bool,
    exclusions_open: bool,
    filter: usize,
    filtered: Option<Vec<devcleaner::Project>>,
    selected: HashSet<PathBuf>,
    preview: Vec<Item>,
    cleaning: Option<JoinHandle<(Vec<PathBuf>, Vec<String>)>>,
}

fn report_volumes(report: &Report, scope: Option<&Scope>, denied: &[PathBuf]) -> Vec<Volume> {
    let mut paths: Vec<_> = report
        .projects
        .iter()
        .flat_map(|p| p.items.iter())
        .filter(|(path, _)| !report.blocked.contains_key(path))
        .map(|(path, _)| path.clone())
        .collect();
    if let Some(Scope::Folder(root)) = scope {
        paths.push(root.clone());
    }
    if let Some(Scope::Set(_, roots)) = scope {
        paths.extend(roots.iter().cloned());
    }
    volumes::measure(
        paths
            .into_iter()
            .filter(|p| !devcleaner::cache::protected(p, denied)),
    )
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
    fn start_demo(&mut self) {
        self.demo = true;
        self.job = None;
        self.report = None;
        self.scope = None;
        self.filtered = None;
        self.selected.clear();
        self.preview.clear();
        self.incomplete.clear();
        self.message.clear();
        self.delta.clear();
        self.moved = 0;
        self.navigate(0);
        let mib = 1024 * 1024;
        let root = PathBuf::from("Demo/workspace");
        let mut report = Report::default();
        let now = std::time::SystemTime::now();
        for (name, stack, dirs) in [
            ("orders-api", "Rust", vec![("target", 8450)]),
            (
                "web-store",
                "JS / TS",
                vec![("node_modules", 5120), ("dist", 1600)],
            ),
            (
                "mobile",
                "JS / TS",
                vec![("node_modules", 2130), (".vite", 280)],
            ),
            ("analytics", "Python", vec![("__pycache__", 320)]),
        ] {
            let path = root.join(name);
            let items: Vec<_> = dirs
                .into_iter()
                .map(|(d, n)| (path.join(d), n * mib))
                .collect();
            let modified = items.iter().map(|(p, _)| (p.clone(), now)).collect();
            report.projects.push(devcleaner::Project {
                path,
                stack: stack.into(),
                items,
                modified,
                latest: Some(now),
                ..Default::default()
            });
        }
        report.blocked.insert(
            root.join("web-store/dist"),
            "В каталоге есть отслеживаемые Git файлы".into(),
        );
        report.blocked.insert(
            root.join("mobile/node_modules"),
            "Символическая ссылка или reparse point".into(),
        );
        let items: devcleaner::snapshots::Snapshot = report
            .projects
            .iter()
            .flat_map(|p| p.items.iter())
            .map(|(p, n)| (p.strip_prefix(&root).unwrap().to_owned(), *n))
            .collect();
        let uncertain = report
            .blocked
            .keys()
            .map(|p| p.strip_prefix(&root).unwrap().to_owned())
            .collect();
        let mut prior = items.clone();
        prior.insert(PathBuf::from("orders-api/target"), 2100 * mib);
        prior.insert(PathBuf::from("mobile/.vite"), 650 * mib);
        prior.remove(&PathBuf::from("analytics/__pycache__"));
        self.snapshots = History::default();
        self.snapshots
            .push(StoredSnapshot {
                scope: "demo".into(),
                captured_at: "2026-12-24T09:00:00Z".into(),
                complete: true,
                items: prior,
                uncertain: Default::default(),
            })
            .unwrap();
        self.snapshots
            .push(StoredSnapshot {
                scope: "demo".into(),
                captured_at: "2026-12-25T09:00:00Z".into(),
                complete: false,
                items,
                uncertain,
            })
            .unwrap();
        self.from_snapshot = 0;
        self.to_snapshot = 1;
        self.volumes = vec![Volume {
            label: "Demo SSD".into(),
            available: Some(128 * 1024 * mib),
            total: Some(512 * 1024 * mib),
        }];
        self.delta = "+6.2 GiB  orders-api/target".into();
        self.report = Some(report);
    }
    fn start(&mut self, scope: Scope) {
        if self.demo {
            return;
        }
        self.volumes.clear();
        self.snapshots = History::default();
        self.snapshots_open = false;
        self.from_snapshot = 0;
        self.to_snapshot = 0;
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
                    self.message = tr("Незавершённый отчёт. Очистка отключена").into();
                    self.incomplete = job
                        .partial
                        .lock()
                        .unwrap()
                        .iter()
                        .map(|(p, n)| (p.clone(), *n))
                        .collect();
                }
                Ok(Ok(report)) => {
                    self.volumes = report_volumes(&report, self.scope.as_ref(), &self.excluded);
                    match state::snapshot_history(
                        self.scope.as_ref().unwrap(),
                        &self.excluded,
                        &report,
                    ) {
                        Ok(history) => {
                            self.snapshots = history;
                            self.to_snapshot = self.snapshots.versions.len().saturating_sub(1);
                            self.from_snapshot = self.to_snapshot.saturating_sub(1);
                        }
                        Err(e) => self.message = e.to_string(),
                    }
                    self.report = Some(report);
                }
                Ok(Err(e)) if e.kind() == io::ErrorKind::Interrupted => {
                    self.message = tr("Незавершённый отчёт. Очистка отключена").into();
                    self.incomplete = job
                        .partial
                        .lock()
                        .unwrap()
                        .iter()
                        .map(|(p, n)| (p.clone(), *n))
                        .collect();
                }
                Ok(Err(e)) => self.message = tr(&e.to_string()).to_owned(),
                Err(_) => self.message = tr("Ошибка сканирования").into(),
            }
        }
        if self.preparing.as_ref().is_some_and(|h| h.is_finished()) {
            self.selected.clear();
            match self.preparing.take().unwrap().join() {
                Ok((items, errors)) => {
                    self.preview = items;
                    if self.preview.is_empty() && errors.is_empty() {
                        self.message = tr("Не найден проверенный байткод.").into();
                    }
                    if !errors.is_empty() {
                        self.message = errors.join("\n");
                    }
                }
                Err(_) => {
                    self.message = i18n::tr("Проверка прервана. Ничего не перемещено.").into()
                }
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
                        self.volumes = report_volumes(report, self.scope.as_ref(), &self.excluded);
                        report
                            .projects
                            .sort_by_cached_key(|p| std::cmp::Reverse(p.bytes()));
                    }
                    self.message = trf!(
                        "В корзине: {count}   •   Ошибок: {}   {}",
                        "In trash: {count}   •   Errors: {}   {}",
                        errors.len(),
                        errors.first().map_or("", String::as_str)
                    );
                }
                Err(_) => self.message = tr("Очистка прервана. Повторите сканирование.").into(),
            }
        }
        if self.job.is_some() || self.cleaning.is_some() || self.preparing.is_some() {
            ctx.request_repaint_after(Duration::from_millis(100));
        }
    }

    fn confirm(&mut self, ctx: &egui::Context) {
        if self.preview.is_empty() {
            return;
        }
        egui::Modal::new(egui::Id::new("review")).show(ctx, |ui| {
            ui.set_width(570.);
            ui.heading(trf!("В корзину  •  {} папок  /  {}", "Move to trash  •  {} folders  /  {}", self.preview.len(),
                size(self.preview.iter().map(|i| i.2).sum())));
            ui.label(tr("Папки переместятся целиком, включая локальные изменения. Проверьте dist, build и окружения Python. Закройте сборки. Зависимости может потребоваться установить заново."));
            egui::ScrollArea::vertical().max_height(240.).show(ui, |ui| {
                let mut remove=None;
                for (i,(_, path, bytes,_,reason)) in self.preview.iter().enumerate() {
                    if ui.button(tr("Снять")).clicked(){remove=Some(i);}
                    ui.label(reason);
                    ui.colored_label(ACCENT, size(*bytes));
                    ui.label(path.display().to_string());
                }
                if let Some(i)=remove{let item=self.preview.remove(i); self.selected.remove(&item.1);}
            });
            ui.label(tr("Использование окружений в других процессах не проверяется. Место освободится после опустошения корзины."));
            ui.horizontal(|ui| {
                if ui.button(tr("Отмена")).clicked() { self.preview.clear(); }
                else if !self.preview.is_empty() && action(ui, tr("Переместить в корзину")) {
                    let items = std::mem::take(&mut self.preview);
                    let english=i18n::english(); self.cleaning = Some(thread::spawn(move || {i18n::set_english(english);state::cleanup(items)}));
                }
            });
        });
    }

    fn render_snapshots(&mut self, ctx: &egui::Context) {
        if !self.snapshots_open {
            return;
        }
        egui::Window::new(i18n::tr("История снимков")).open(&mut self.snapshots_open).default_width(720.).show(ctx,|ui| {
            ui.weak(i18n::tr("Сравнение логического размера. Не доказывает причину роста или освобождённый объём."));
            let versions=&self.snapshots.versions;
            if versions.len()<2 { ui.label(i18n::tr("Нужны два снимка одной области. Повторите сканирование.")); return; }
            self.from_snapshot=self.from_snapshot.min(versions.len()-1); self.to_snapshot=self.to_snapshot.min(versions.len()-1);
            ui.horizontal_wrapped(|ui| {
                ui.label(i18n::tr("От снимка"));
                egui::ComboBox::from_id_salt("snapshot-from").selected_text(&versions[self.from_snapshot].captured_at).show_ui(ui,|ui| {for (idx,v) in versions.iter().enumerate(){ui.selectable_value(&mut self.from_snapshot,idx,&v.captured_at);}});
                ui.label(i18n::tr("До снимка"));
                egui::ComboBox::from_id_salt("snapshot-to").selected_text(&versions[self.to_snapshot].captured_at).show_ui(ui,|ui| {for (idx,v) in versions.iter().enumerate(){ui.selectable_value(&mut self.to_snapshot,idx,&v.captured_at);}});
            });
            let changes=match compare_versions(&versions[self.from_snapshot],&versions[self.to_snapshot]) {Ok(v)=>v,Err(e)=>{ui.label(e.to_string());return;}};
            if changes.is_empty(){ui.label(i18n::tr("Изменения не обнаружены"));}
            if !versions[self.from_snapshot].complete || !versions[self.to_snapshot].complete {ui.colored_label(GOLD,i18n::tr("Часть данных недоступна; отсутствие записи не означает удаление."));}
            egui::ScrollArea::vertical().max_height(380.).show(ui,|ui| {
                for change in changes {
                    let (label,color)=match change.kind { ChangeKind::Added=>("Появилось",ACCENT), ChangeKind::Grown=>("Выросло",GOLD), ChangeKind::Shrunk=>("Уменьшилось",ACCENT), ChangeKind::Missing=>("Исчезло из скана",MUTED), ChangeKind::Unknown=>("Неизвестно",MUTED) };
                    ui.separator(); ui.horizontal_wrapped(|ui| {ui.colored_label(color,i18n::tr(label));ui.label(format!("{} → {}",bytes_option(change.before),bytes_option(change.after)));ui.strong(change.path.display().to_string());});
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
                        .selected_text([tr("По объёму"), tr("По имени"), tr("По дате")][self.sort])
                        .show_ui(ui, |ui| {
                            for (n, title) in [tr("По объёму"), tr("По имени"), tr("По дате")]
                                .iter()
                                .enumerate()
                            {
                                changed |= ui.selectable_value(&mut self.sort, n, *title).changed();
                            }
                        });
                    egui::ComboBox::from_id_salt("risk")
                        .selected_text(
                            self.criteria
                                .risk
                                .map(|n| tr(LEVEL[n]))
                                .unwrap_or(tr("Любой риск")),
                        )
                        .show_ui(ui, |ui| {
                            changed |= ui
                                .selectable_value(&mut self.criteria.risk, None, tr("Любой риск"))
                                .changed();
                            for (n, title) in LEVEL.iter().enumerate() {
                                changed |= ui
                                    .selectable_value(&mut self.criteria.risk, Some(n), tr(title))
                                    .changed();
                            }
                        });
                    ui.label(tr("От"));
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
                    if ui.button(tr("Сброс фильтров")).clicked() {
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
                                .hint_text(tr("Найти проект по пути")),
                        )
                        .changed();
                    if changed {
                        self.selected.clear();
                        self.page = 0;
                        self.filtered = None;
                    }
                    ui.label(tr("Возраст папок"));
                    for days in [0, 30, 90, 180] {
                        let label = if days == 0 {
                            tr("Все").into()
                        } else {
                            trf!("{days}+ дн.", "{days}+ days")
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
                    for (i, label) in [
                        tr("Все"),
                        tr("Проекты"),
                        tr("Окружения Python"),
                        tr("Кэши пакетов"),
                    ]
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
                        ui.colored_label(ACCENT, [tr("Зависимости"), tr("Сборки"), tr("Кэш")][i]);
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
                        item_risk(report, path, p.kind).0,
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
            ui.label(title(ui,if self.tab==2{tr("Кэши пакетов")}else{tr("Результаты")},19.));
            ui.colored_label(MUTED,format!("{}  /  {}",rows.len(),size(total)));
            if report.errors>0{ui.colored_label(GOLD,trf!("Ошибок: {}", "Errors: {}",report.errors));}
            ui.menu_button(tr("Подробнее"),|ui|{
                ui.set_max_width(380.);
                ui.label(trf!("Проверено: {}   Ссылок: {}   Исключено: {}", "Checked: {}   Links: {}   Excluded: {}",report.visited,report.links,report.excluded));
                ui.label(tr("Логический размер. Жёсткие ссылки, сжатие и разреженные файлы влияют на занятое место."));
                ui.separator();ui.strong(tr("Что выросло с прошлого раза?"));ui.label(i18n::tr("Откройте историю снимков для сравнения."));
            });
            if ui.add_enabled(!self.demo,egui::Button::new(tr("Проверить рекомендуемый байткод"))).clicked() {
                self.selected.clear();
                let mut work=Vec::new();
                for p in &rows { for (path,n) in &p.items { if path.ends_with("__pycache__") && selectable(report,path,self.demo) { if let Some(stamp)=report.metadata.get(path) {work.push((p.path.clone(),path.clone(),*n,stamp.clone(),p.kind));} } } }
                if work.is_empty() {self.message=tr("Не найден проверенный байткод.").into();} else {self.preparing=Some(launch_preparation(work,self.excluded.clone(),true));}
            }
            if ui.add_enabled(!self.demo,egui::Button::new(tr("Выбрать всё"))).on_hover_text(tr("Все подходящие папки на всех страницах")).clicked(){
                self.selected=select_all_eligible(&rows,report,self.demo);
            }
        });
        ui.horizontal_wrapped(|ui| {
            if ui.button(i18n::tr("История снимков")).clicked() {
                self.snapshots_open = true;
            }
            ui.weak(i18n::tr(
                "Измеренный логический размер, не объём освобождения",
            ));
        });
        if self.tab == 0 && !self.volumes.is_empty() {
            egui::Frame::new()
                .fill(CARD)
                .inner_margin(12)
                .corner_radius(10.)
                .show(ui, |ui| {
                    ui.strong(i18n::tr("Свободное место по разделам"));
                    for volume in &self.volumes {
                        ui.label(format!(
                            "{}  ·  {} / {}",
                            volume.label,
                            bytes_option(volume.available),
                            bytes_option(volume.total)
                        ));
                    }
                    ui.weak(i18n::tr(
                        "Сведения о разделах не означают, что найденные файлы можно освободить.",
                    ));
                });
        }
        if rows.is_empty() {
            ui.label(tr("Нет подходящих папок. Проверьте фильтры и исключения."));
        }
        const PAGE: usize = 60;
        let pages = rows.len().div_ceil(PAGE);
        self.page = self.page.min(pages.saturating_sub(1));
        if pages > 1 {
            ui.horizontal_wrapped(|ui| {
                if ui
                    .add_enabled(self.page > 0, egui::Button::new(tr("Назад")))
                    .clicked()
                {
                    self.page -= 1;
                }
                ui.label(format!("{} / {}", self.page + 1, pages));
                if ui
                    .add_enabled(self.page + 1 < pages, egui::Button::new(tr("Далее")))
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
                                        if ui
                                            .add_enabled(
                                                !self.demo,
                                                egui::Button::new(tr("Открыть папку")),
                                            )
                                            .clicked()
                                        {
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
                                        if ui
                                            .add_enabled(
                                                !self.demo,
                                                egui::Button::new(tr("Исключить проект")),
                                            )
                                            .clicked()
                                        {
                                            self.pending = Some(p.path.clone());
                                        }
                                    });
                                    ui.colored_label(MUTED, p.path.display().to_string());
                                    for (path, n) in &p.items {
                                        let (level, reason) =
                                            if self.demo && !report.blocked.contains_key(path) {
                                                (1, "Демо: проверка и очистка недоступны")
                                            } else {
                                                item_risk(report, path, p.kind)
                                            };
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
                                                    ui.add_enabled(
                                                        selectable(report, path, self.demo),
                                                        egui::Checkbox::new(
                                                            &mut checked,
                                                            title(ui, name.to_string(), 14.),
                                                        ),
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
                                            ui.colored_label(
                                                clr,
                                                trf!("{} риск", "{} risk", tr(LEVEL[level])),
                                            );
                                            if ui
                                                .add_enabled(
                                                    !self.demo,
                                                    egui::Button::new(tr("Исключить")).small(),
                                                )
                                                .on_hover_text(tr("Исключить эту папку"))
                                                .clicked()
                                            {
                                                self.pending = Some(path.clone());
                                            }
                                        });
                                        if report.blocked.contains_key(path) {
                                            ui.colored_label(
                                                GOLD,
                                                i18n::tr(
                                                    "Только просмотр · размер может быть неполным",
                                                ),
                                            );
                                        }
                                        ui.label(
                                            RichText::new(i18n::tr(reason)).size(13.).color(MUTED),
                                        );
                                    }
                                });
                        }
                    }
                });
        }
    }

    fn selection_bar(&mut self, ctx: &egui::Context) {
        let Some(report) = &self.report else { return };
        if self.tab == 5 || self.demo {
            return;
        }
        egui::TopBottomPanel::bottom("selection")
            .frame(egui::Frame::new().fill(SIDE).inner_margin(15))
            .show(ctx, |ui| {
                ui.add_enabled_ui(self.cleaning.is_none() && self.preparing.is_none(), |ui| {
                    let bytes = report
                        .projects
                        .iter()
                        .flat_map(|p| &p.items)
                        .filter(|i| self.selected.contains(&i.0))
                        .map(|i| i.1)
                        .sum();
                    ui.horizontal_wrapped(|ui| {
                        ui.add_space(10.);
                        ui.colored_label(
                            MUTED,
                            trf!(
                                "Выбрано папок: {}",
                                "Folders selected: {}",
                                self.selected.len()
                            ),
                        );
                        ui.label(title(ui, size(bytes), 17.).color(ACCENT));
                        if !self.selected.is_empty() && ui.button(tr("Снять выбор")).clicked()
                        {
                            self.selected.clear();
                        }
                        let remaining = ui.available_rect_before_wrap().width();
                        if remaining > 210. {
                            ui.add_space(remaining - 202.);
                        }
                        ui.add_enabled_ui(!self.selected.is_empty(), |ui| {
                            if action(ui, tr("Проверить и очистить")) {
                                let mut work = Vec::new();
                                for p in &report.projects {
                                    for (path, n) in &p.items {
                                        if self.selected.contains(path)
                                            && selectable(report, path, self.demo)
                                        {
                                            if let Some(stamp) = report.metadata.get(path) {
                                                work.push((
                                                    p.path.clone(),
                                                    path.clone(),
                                                    *n,
                                                    stamp.clone(),
                                                    p.kind,
                                                ));
                                            }
                                        }
                                    }
                                }
                                self.preparing =
                                    Some(launch_preparation(work, self.excluded.clone(), false));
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
        if let Some(path) = self.pending.take().filter(|_| !self.demo) {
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
                ui.add_enabled_ui(
                    self.job.is_none()
                        && self.cleaning.is_none()
                        && self.preparing.is_none()
                        && self.preview.is_empty(),
                    |ui| {
                        ui.spacing_mut().item_spacing.y = 5.;
                        for (idx, label) in [
                            (0, tr("Обзор")),
                            (1, tr("Проекты")),
                            (2, tr("Кэши")),
                            (5, "Docker"),
                            (6, tr("Наборы папок")),
                            (3, tr("История")),
                            (4, tr("Настройки")),
                        ] {
                            if idx == 6 && !short {
                                ui.add_space(12.);
                                ui.separator();
                                ui.add_space(12.);
                            }
                            if ui
                                .add_enabled_ui(!self.demo || idx == 0 || idx == 1, |ui| {
                                    nav(ui, idx, label, self.tab == idx, narrow)
                                })
                                .inner
                            {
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
                    },
                );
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
                        if ui.selectable_label(i18n::english(), "EN / RU").clicked() {
                            let english = !i18n::english();
                            i18n::set_english(english);
                            self.filtered = None;
                            if !self.demo {
                                let _ = state::atomic_write(
                                    "language.txt",
                                    if english { b"en" } else { b"ru" },
                                );
                            }
                        }
                        if self.demo && ui.button(i18n::tr("Выйти из демо")).clicked() {
                            *self = App::default();
                            self.excluded = state::exclusions().unwrap_or_default();
                            self.sets = state::sets().unwrap_or_default();
                        }
                        if !self.demo && nav(ui, 7, tr("Корзина"), false, narrow) {
                            if let Err(e) = state::open_trash() {
                                self.message = e.to_string()
                            }
                        }
                        if !narrow && ui.available_height() > 105. && self.report.is_some() {
                            ui.separator();
                            ui.colored_label(
                                MUTED,
                                trf!("В корзину: {}", "Moved to trash: {}", size(self.moved)),
                            );
                            ui.weak(i18n::tr("Не равно освобождённому месту"));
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
                            [tr("Обзор"), tr("Проекты"), tr("Кэши")][self.tab],
                            if narrow { 23. } else { 29. },
                        ));
                        let remaining = ui.available_rect_before_wrap().width();
                        if remaining > 403. {
                            ui.add_space(remaining - 386.);
                        }
                        if let Some(job) = &self.job {
                            if ui.button(tr("Остановить")).clicked() {
                                job.cancel.store(true, Ordering::Relaxed);
                            }
                        } else if self.preparing.is_some() {
                            ui.spinner();
                            ui.label(i18n::tr("Проверяем выбранные папки"));
                        } else if self.cleaning.is_some() {
                            ui.spinner();
                            ui.label(tr("Перенос в корзину"));
                        } else if !self.demo && self.preview.is_empty() {
                            if let Some(scope) = self.scope.as_ref() {
                                if ui.button(tr("Повторить")).clicked() {
                                    self.start(scope.clone());
                                }
                            }
                            if ui.button(tr("Выбрать папку")).clicked() {
                                if let Some(path) = rfd::FileDialog::new().pick_folder() {
                                    self.start(Scope::Folder(path));
                                }
                            }
                            if action(ui, tr("Вся система")) {
                                self.start(Scope::System);
                            }
                        }
                    });
                    if let Some(scope) = &self.scope {
                        let text = match scope {
                            Scope::Set(name, paths) => {
                                trf!("{name}  /  {} папок", "{name}  /  {} folders", paths.len())
                            }
                            Scope::Folder(p) => p.display().to_string(),
                            Scope::Caches => tr("Кэши пакетов текущего пользователя").into(),
                            Scope::System => tr("Локальные диски без служебных каталогов").into(),
                        };
                        ui.add(egui::Label::new(RichText::new(&text).color(MUTED)).truncate())
                            .on_hover_text(&text);
                    }
                    ui.add_space(3.);
                }
                if self.demo {
                    ui.colored_label(
                        ACCENT,
                        i18n::tr("Демо · вымышленные данные · только просмотр"),
                    );
                }
                if !self.message.is_empty() {
                    ui.colored_label(Color32::LIGHT_YELLOW, &self.message);
                }
                if let Some(job) = &self.job {
                    ui.vertical_centered(|ui| {
                        ui.add_space(110.);
                        ui.add(egui::Spinner::new().size(48.).color(ACCENT));
                        ui.heading(tr("Ищем проекты"));
                        ui.label(job.current.lock().unwrap().display().to_string());
                        ui.label(trf!(
                            "Проверено объектов: {}",
                            "Items checked: {}",
                            job.progress.load(Ordering::Relaxed)
                        ));
                        let partial = job.partial.lock().unwrap();
                        ui.label(trf!(
                            "Предварительно найдено: {}",
                            "Provisional results: {}",
                            partial.len()
                        ));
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
                                tr("Где хранятся ваши проекты?"),
                                if narrow { 26. } else { 34. },
                            ));
                            ui.label(
                                RichText::new(tr("Проверьте размер зависимостей, сборок и кэшей."))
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
                                            title(ui, tr("Выбрать папку"), 15.).color(BG),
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
                                        egui::Button::new(tr("Проверить все диски")),
                                    )
                                    .clicked()
                                {
                                    self.start(Scope::System);
                                }
                            });
                            ui.add_space(16.);
                            if ui.button(i18n::tr("Попробовать демо")).clicked() {
                                self.start_demo();
                            }
                            ui.colored_label(MUTED, tr("Сканирование не меняет файлы"));
                        });
                    });
                } else {
                    egui::ScrollArea::vertical()
                        .id_salt((self.tab, self.page))
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            ui.add_enabled_ui(
                                self.cleaning.is_none()
                                    && self.preparing.is_none()
                                    && self.preview.is_empty(),
                                |ui| self.results(ui),
                            );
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
        if !self.demo {
            self.preferences(ctx);
            self.confirm(ctx);
        }
        self.render_snapshots(ctx);
        if self.smoke && self.job.is_none() {
            let r = self.report.as_ref().expect("smoke scan");
            assert!(r
                .projects
                .iter()
                .any(|p| p.items.iter().any(|i| i.0.ends_with("dist"))));
            if self.demo {
                assert!(self.snapshots.versions.len() == 2);
                assert!(self.preparing.is_none() && self.cleaning.is_none());
            }
            assert!(self.filtered.is_some());
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }
}

#[cfg(test)]
mod interface_tests {
    use super::*;
    #[test]
    fn preparation_checks_current_exclusions_first() {
        let root = tempfile::tempdir().unwrap();
        let app = root.path();
        let target = app.join("dist");
        std::fs::create_dir(&target).unwrap();
        std::fs::write(app.join("package.json"), "{}").unwrap();
        std::fs::write(target.join("data"), "abc").unwrap();
        let report = devcleaner::scan(app, &AtomicBool::new(false), |_| {}).unwrap();
        let expected = report.metadata[&target].clone();
        let work = vec![(app.to_owned(), target.clone(), 3, expected, "")];
        let (items, errors) =
            state::prepare_candidates(work, &[], || Ok(vec![target.clone()]), false);
        assert!(items.is_empty());
        assert!(errors[0].contains("Защищённая папка"));
    }
    #[test]
    fn blocked_items_are_never_selectable() {
        let mut report = scan_fixture();
        let path = report.projects[0].items[0].0.clone();
        report.blocked.insert(path.clone(), "symlink".into());
        assert!(!selectable(&report, &path, false));
        assert!(!selectable(&report, &path, true));
        let rows: Vec<_> = report.projects.iter().collect();
        assert!(!select_all_eligible(&rows, &report, false).contains(&path));
        assert!(select_all_eligible(&rows, &report, true).is_empty());
    }
    #[test]
    fn demo_remains_read_only() {
        let mut app = App::default();
        app.start_demo();
        assert!(app.demo);
        assert!(app.job.is_none());
        assert!(app.report.as_ref().unwrap().projects.iter().all(|p| p
            .items
            .iter()
            .all(|(path, _)| !selectable(app.report.as_ref().unwrap(), path, app.demo))));
        assert!(!app.snapshots.versions.is_empty());
    }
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
        // Win32 VMs and remote sessions may expose only OpenGL 1.1. Use WGPU
        // on Windows; it can select the Direct3D12 software adapter as well.
        #[cfg(windows)]
        renderer: eframe::Renderer::Wgpu,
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
            let args: Vec<_> = std::env::args_os().collect();
            if args.get(1).is_some_and(|a| {
                a == "--demo"
                    || a == "--demo-projects"
                    || a == "--demo-history"
                    || a == "--smoke-demo"
            }) {
                app.start_demo();
                app.smoke = args[1] == "--smoke-demo";
                if args[1] == "--demo-projects" {
                    app.navigate(1);
                    app.focus = Some(PathBuf::from("Demo/workspace/web-store"));
                }
                if args[1] == "--demo-history" {
                    app.snapshots_open = true;
                }
                if args.iter().any(|a| a == "--en") {
                    i18n::set_english(true);
                }
                return Ok(Box::new(app));
            }
            i18n::set_english(
                state::location("language.txt")
                    .and_then(std::fs::read_to_string)
                    .is_ok_and(|s| s == "en"),
            );
            if let Err(e) = state::trim_history() {
                app.message = trf!("Журнал недоступен: {e}", "History unavailable: {e}");
            }
            app.excluded = state::exclusions()?;
            app.sets = state::sets()?;
            if std::env::args().nth(1).as_deref() == Some("--smoke") {
                app.smoke = true;
                app.start(Scope::Folder(std::env::args_os().nth(2).unwrap().into()));
            }
            Ok(Box::new(app))
        }),
    )
}
