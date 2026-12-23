use super::*;
use devcleaner::cache::protected;
use devcleaner::safety::*;
use std::fs;

pub fn location(name: &str) -> io::Result<PathBuf> {
    let dir = dirs::data_local_dir()
        .ok_or_else(|| io::Error::other("Нет папки данных"))?
        .join("DevCleaner");
    fs::create_dir_all(&dir)?;
    Ok(dir.join(name))
}

pub fn exclusions() -> io::Result<Vec<PathBuf>> {
    match fs::read(location("excluded.json")?) {
        Ok(data) => serde_json::from_slice(&data).map_err(io::Error::other),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(e) => Err(e),
    }
}

pub fn save(paths: &[PathBuf]) -> io::Result<()> {
    atomic_write("excluded.json", &serde_json::to_vec_pretty(paths)?)
}
pub fn atomic_write(name: &str, bytes: &[u8]) -> io::Result<()> {
    use std::io::Write;
    let path = location(name)?;
    let mut tmp = tempfile::NamedTempFile::new_in(path.parent().unwrap())?;
    tmp.write_all(bytes)?;
    tmp.persist(path).map_err(|e| e.error)?;
    Ok(())
}

pub fn record(path: &std::path::Path, bytes: u64, status: &str) -> io::Result<()> {
    let line = format!(
        "{}   •   {}   •   {}   •   {}",
        chrono::Local::now().format("%d.%m.%Y %H:%M"),
        status,
        size(bytes),
        path.display()
    )
    .replace(['\n', '\r'], " ");
    write_history(&append_log(&read_history()?, &line))
}
fn read_history() -> io::Result<String> {
    match fs::read_to_string(location("history.log")?) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(String::new()),
        x => x,
    }
}
fn write_history(data: &str) -> io::Result<()> {
    atomic_write("history.log", data.as_bytes())
}
pub fn trim_history() -> io::Result<()> {
    let data = read_history()?;
    if data.lines().count() > 500 {
        write_history(&bounded(&data))?
    }
    Ok(())
}
pub fn open_trash() -> io::Result<()> {
    #[cfg(windows)]
    let cmd = ("explorer.exe", "shell:RecycleBinFolder");
    #[cfg(not(windows))]
    let cmd = ("xdg-open", "trash:///");
    std::process::Command::new(cmd.0)
        .arg(cmd.1)
        .spawn()
        .map(|_| ())
}

impl App {
    pub fn preferences(&mut self, ctx: &egui::Context) {
        if self.clear_log {
            egui::Modal::new(egui::Id::new("clear-log")).show(ctx, |ui| {
                ui.heading("Очистить только журнал?");
                ui.label("Корзина, файлы и исключения останутся без изменений.");
                if ui.button("Отмена").clicked() {
                    self.clear_log = false
                }
                if ui.button("Очистить историю").clicked() {
                    match write_history("") {
                        Ok(()) => self.history.clear(),
                        Err(e) => self.message = e.to_string(),
                    }
                    self.clear_log = false;
                }
            });
        }
        if self.history_open {
            egui::Window::new("История очисток")
                .open(&mut self.history_open)
                .default_width(620.)
                .show(ctx, |ui| {
                    if ui
                        .add_enabled(
                            self.cleaning.is_none(),
                            egui::Button::new("Очистить историю"),
                        )
                        .clicked()
                    {
                        self.clear_log = true;
                    }
                    ui.weak("Последние 500 записей  •  время, результат, размер и путь");
                    egui::ScrollArea::vertical()
                        .max_height(380.)
                        .show(ui, |ui| {
                            if self.history.is_empty() {
                                ui.label("Пока нет записей");
                            }
                            for line in self.history.lines().rev().take(500) {
                                ui.label(line);
                                ui.separator();
                            }
                        });
                });
        }
        if !self.exclusions_open {
            return;
        }
        let mut next = self.excluded.clone();
        egui::Window::new("Настройки")
            .open(&mut self.exclusions_open)
            .default_width(570.)
            .show(ctx, |ui| {
                ui.collapsing("Шрифт Manrope и лицензия", |ui| {
                    egui::ScrollArea::vertical()
                        .id_salt("license")
                        .max_height(130.)
                        .show(ui, |ui| {
                            ui.label(include_str!("../assets/OFL.txt"));
                        });
                });
                ui.heading("Исключения");
                ui.label("Эти папки, их содержимое и содержащие их каталоги защищены от очистки.");
                ui.add_enabled_ui(self.cleaning.is_none() && self.preview.is_empty(), |ui| {
                    if ui.button("Добавить папку").clicked() {
                        if let Some(p) = rfd::FileDialog::new().pick_folder() {
                            if !next.contains(&p) {
                                next.push(p);
                            }
                        }
                    }
                    egui::ScrollArea::vertical()
                        .max_height(310.)
                        .show(ui, |ui| {
                            for path in &self.excluded {
                                ui.horizontal(|ui| {
                                    if ui.button("Убрать").clicked() {
                                        next.retain(|p| p != path);
                                    }
                                    ui.label(path.display().to_string());
                                });
                            }
                        });
                });
            });
        if next != self.excluded {
            match save(&next) {
                Ok(()) => {
                    self.filtered = None;
                    self.excluded = next;
                    self.selected.clear();
                    self.page = 0;
                }
                Err(e) => self.message = format!("Ошибка сохранения: {e}"),
            }
        }
    }

    pub fn show_history(&mut self) {
        self.history_open = true;
        self.history = match location("history.log").and_then(fs::read_to_string) {
            Ok(data) => data,
            Err(e) if e.kind() == io::ErrorKind::NotFound => String::new(),
            Err(e) => e.to_string(),
        };
    }
}

pub fn cleanup(items: Vec<Item>) -> (Vec<PathBuf>, Vec<String>) {
    let mut done = Vec::new();
    let mut errors = Vec::new();
    for (project, path, bytes, stamp, _) in items {
        let result = validate(&project, &path).and_then(|_| {
            checked_move(&path, &stamp, |p| {
                if protected(p, &exclusions()?) {
                    return Err(io::Error::other("Защищённая папка"));
                }
                validate(&project, p)?;
                trash::delete(p).map_err(|e| io::Error::other(e.to_string()))
            })
        });
        let status = match result {
            Ok(()) => {
                done.push(path.clone());
                "В корзине".to_owned()
            }
            Err(e) => {
                errors.push(format!("{}: {e}", path.display()));
                format!("Ошибка: {e}")
            }
        };
        if let Err(e) = record(&path, bytes, &status) {
            errors.push(format!("Ошибка журнала: {e}"));
        }
    }
    (done, errors)
}

pub type Sets = std::collections::BTreeMap<String, Vec<PathBuf>>;
pub fn sets() -> io::Result<Sets> {
    match fs::read(location("workspaces.json")?) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Sets::new()),
        data => Ok(serde_json::from_slice(&data?)?),
    }
}
pub fn compare(scope: &Scope, excluded: &[PathBuf], report: &Report) -> io::Result<String> {
    use devcleaner::snapshots::*;
    let mut denied = excluded.to_vec();
    denied.sort();
    let key = blake3::hash(format!("v1 {scope:?} {denied:?}").as_bytes()).to_hex();
    let name = format!("scan-{key}.json");
    let after = snapshot(report);
    let message = match fs::read(location(&name)?) {
        Ok(bytes) => {
            let changes = growth(&serde_json::from_slice(&bytes)?, &after);
            if changes.is_empty() {
                "Рост не обнаружен".into()
            } else {
                changes
                    .iter()
                    .take(5)
                    .map(|(p, n)| format!("+{}   {}", size(*n), p.display()))
                    .collect::<Vec<_>>()
                    .join("\n")
            }
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => "Первый снимок для этой области".into(),
        Err(e) => return Err(e),
    };
    atomic_write(&name, &serde_json::to_vec(&after)?)?;
    Ok(message)
}
impl App {
    pub fn workspaces(&mut self, ctx: &egui::Context) {
        let mut launch = None;
        egui::Window::new("Рабочие папки")
            .open(&mut self.sets_open)
            .show(ctx, |ui| {
                ui.text_edit_singleline(&mut self.set_name);
                let name = self.set_name.trim().to_owned();
                if ui
                    .add_enabled(
                        !name.is_empty() && !self.sets.contains_key(&name),
                        egui::Button::new("Выбрать папки и сохранить"),
                    )
                    .clicked()
                {
                    if let Some(paths) = rfd::FileDialog::new().pick_folders() {
                        self.sets
                            .insert(name.clone(), devcleaner::snapshots::normalize(paths));
                        self.set_name.clear();
                        if let Err(e) = serde_json::to_vec(&self.sets)
                            .map_err(io::Error::other)
                            .and_then(|v| atomic_write("workspaces.json", &v))
                        {
                            self.message = e.to_string();
                            self.sets.remove(&name);
                        }
                    }
                }
                for (key, paths) in &self.sets {
                    if ui.button(key.as_str()).clicked() {
                        launch = Some(Scope::Set(key.clone(), paths.clone()))
                    }
                    for p in paths {
                        ui.weak(p.display().to_string());
                    }
                }
            });
        if let Some(scope) = launch {
            self.sets_open = false;
            self.start(scope)
        }
    }
}
