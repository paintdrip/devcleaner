use super::*;
use devcleaner::cache::protected;
use std::fs;
use std::io::Write;

fn location(name: &str) -> io::Result<PathBuf> {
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

fn save(paths: &[PathBuf]) -> io::Result<()> {
    let tmp = location("excluded.tmp")?;
    fs::write(&tmp, serde_json::to_vec_pretty(paths)?)?;
    fs::rename(tmp, location("excluded.json")?)
}

pub fn record(path: &std::path::Path, bytes: u64, status: &str) -> io::Result<()> {
    let mut log = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(location("history.log")?)?;
    writeln!(
        log,
        "{}   •   {}   •   {}   •   {}",
        chrono::Local::now().format("%d.%m.%Y %H:%M"),
        status.replace(['\n', '\r'], " "),
        size(bytes),
        path.display().to_string().replace(['\n', '\r'], " ")
    )
}

impl App {
    pub fn preferences(&mut self, ctx: &egui::Context) {
        if self.history_open {
            egui::Window::new("История очисток")
                .open(&mut self.history_open)
                .default_width(620.)
                .show(ctx, |ui| {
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
        egui::Window::new("Исключения")
            .open(&mut self.exclusions_open)
            .default_width(570.)
            .show(ctx, |ui| {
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
    let Ok(paths) = exclusions() else {
        return (done, vec!["Не удалось прочитать исключения".into()]);
    };
    for (project, path, bytes) in items {
        let result = if protected(&path, &paths) {
            Err(io::Error::other("Защищённая папка"))
        } else {
            validate(&project, &path)
                .and_then(|_| trash::delete(&path).map_err(|e| io::Error::other(e.to_string())))
        };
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
