#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

use devcleaner::{scan, size, Report};
use eframe::egui::{self, Color32, RichText};
use std::{
    io,
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, AtomicUsize, Ordering},
        Arc,
    },
    thread::{self, JoinHandle},
    time::Duration,
};

const GREEN: Color32 = Color32::from_rgb(89, 222, 169);

struct Job {
    handle: JoinHandle<io::Result<Report>>,
    cancel: Arc<AtomicBool>,
    progress: Arc<AtomicUsize>,
}

#[derive(Default)]
struct App {
    root: Option<PathBuf>,
    job: Option<Job>,
    report: Option<Report>,
    message: String,
    search: String,
    age: u64,
}

impl App {
    fn start(&mut self, root: PathBuf) {
        self.root = Some(root.clone());
        self.report = None;
        self.message.clear();
        self.search.clear();
        self.age = 0;
        let cancel = Arc::new(AtomicBool::new(false));
        let progress = Arc::new(AtomicUsize::new(0));
        let (stop, count) = (cancel.clone(), progress.clone());
        let handle = thread::spawn(move || {
            scan(&root, &stop, |n| count.store(n, Ordering::Relaxed))
        });
        self.job = Some(Job { handle, cancel, progress });
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        if self.job.as_ref().is_some_and(|job| job.handle.is_finished()) {
            let job = self.job.take().unwrap();
            match job.handle.join() {
                Ok(Ok(report)) => self.report = Some(report),
                Ok(Err(e)) if e.kind() == io::ErrorKind::Interrupted => {
                    self.message = "Сканирование остановлено".into();
                }
                Ok(Err(e)) => self.message = e.to_string(),
                Err(_) => self.message = "Ошибка сканирования".into(),
            }
        }
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.spacing_mut().item_spacing = egui::vec2(12., 10.);
            ui.add_space(10.);
            ui.horizontal(|ui| {
                ui.label(RichText::new("DevCleaner").size(25.).strong());
                ui.colored_label(GREEN, "Только просмотр");
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if let Some(job) = &self.job {
                        if ui.button("Остановить").clicked() {
                            job.cancel.store(true, Ordering::Relaxed);
                        }
                    } else if ui.button("Выбрать папку").clicked() {
                        if let Some(path) = rfd::FileDialog::new().pick_folder() {
                            self.start(path);
                        }
                    } else if let Some(path) = &self.root {
                        if ui.button("Повторить").clicked() {
                            self.start(path.clone());
                        }
                    }
                });
            });
            ui.separator();
            if let Some(root) = &self.root {
                ui.weak(root.display().to_string());
            } else {
                ui.vertical_centered(|ui| {
                    ui.add_space(ui.available_height() * 0.28);
                    ui.heading("Сколько места занимают зависимости и сборки?");
                    ui.label("Выберите папку с проектами. Все файлы останутся на месте.");
                    if ui.add_sized([215., 42.], egui::Button::new("Начать сканирование")).clicked() {
                        if let Some(path) = rfd::FileDialog::new().pick_folder() {
                            self.start(path);
                        }
                    }
                });
            }
            if let Some(job) = &self.job {
                ui.horizontal(|ui| {
                    ui.spinner();
                    ui.label(format!("Проверено объектов: {}", job.progress.load(Ordering::Relaxed)));
                });
                ctx.request_repaint_after(Duration::from_millis(100));
            }
            if !self.message.is_empty() {
                ui.colored_label(Color32::LIGHT_YELLOW, &self.message);
            }
            let Some(report) = &self.report else { return };
            let query = self.search.to_lowercase();
            let rows: Vec<_> = report.projects.iter().filter(|p| {
                (self.age == 0 || p.days().is_some_and(|d| d >= self.age))
                    && (query.is_empty() || p.path.to_string_lossy().to_lowercase().contains(&query))
            }).collect();
            ui.horizontal(|ui| {
                ui.label(RichText::new(size(rows.iter().map(|p| p.bytes()).sum())).size(30.).color(GREEN));
                ui.label(format!("Проекты: {} из {}", rows.len(), report.projects.len()));
                ui.label(format!("Пропущено ссылок: {}", report.links));
                if report.errors > 0 {
                    ui.colored_label(Color32::LIGHT_YELLOW, format!("Ошибок: {}", report.errors));
                }
            });
            ui.weak("Сумма размеров файлов. Реально освободиться может меньше.");
            ui.horizontal(|ui| {
                ui.add(egui::TextEdit::singleline(&mut self.search).hint_text("Поиск по пути"));
                ui.label("Без изменений");
                for days in [0, 30, 90, 180] {
                    let label = if days == 0 { "Все".into() } else { format!("{days}+ дн.") };
                    ui.selectable_value(&mut self.age, days, label);
                }
            });
            ui.separator();
            if rows.is_empty() {
                ui.label("Проектов по этим условиям нет.");
            }
            egui::ScrollArea::vertical().show(ui, |ui| {
                for p in rows {
                    let age = p.days().map_or_else(|| "нет даты".into(), |d| format!("{d} дн. назад"));
                    let title = format!("{}    {}    {}", size(p.bytes()), age, p.path.display());
                    egui::CollapsingHeader::new(title).id_salt(&p.path).show(ui, |ui| {
                        if p.items.is_empty() {
                            ui.weak("Подходящие каталоги не найдены");
                        }
                        for (path, bytes) in &p.items {
                            ui.label(format!("{}    {}", size(*bytes), path.display()));
                        }
                    });
                }
            });
        });
    }
}

fn main() -> eframe::Result {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([980., 660.])
            .with_min_inner_size([700., 430.]),
        ..Default::default()
    };
    eframe::run_native("DevCleaner", options, Box::new(|cc| {
        cc.egui_ctx.set_visuals(egui::Visuals::dark());
        Ok(Box::<App>::default())
    }))
}
