use super::*;
use devcleaner::docker;

#[derive(Default)]
pub struct Panel {
    result: Option<docker::Inventory>,
    pending: Option<(String, Vec<String>)>,
    task: Option<JoinHandle<(String, docker::Result<docker::Inventory>)>>,
    message: String,
}
impl Panel {
    pub fn refresh(&mut self) {
        if self.task.is_none() {
            self.message.clear();
            self.task = Some(thread::spawn(|| (String::new(), docker::local())));
        }
    }
    pub fn render(&mut self, ui: &mut Ui) {
        if self.task.as_ref().is_some_and(|j| j.is_finished()) {
            let (msg, out) = self
                .task
                .take()
                .unwrap()
                .join()
                .unwrap_or_else(|_| (String::new(), Err("Сбой обращения к Docker".into())));
            self.message = msg;
            match out {
                Ok(data) => self.result = Some(data),
                Err(e) => {
                    self.result = None;
                    self.message.push_str(&format!(" {e}"))
                }
            }
        }
        ui.horizontal_wrapped(|ui| {
            ui.heading("Docker");
            ui.colored_label(MUTED, docker::LOCAL);
            if ui
                .add_enabled(self.task.is_none(), egui::Button::new("Обновить"))
                .clicked()
            {
                self.refresh()
            }
        });
        if self.task.is_some() {
            ui.spinner();
            ui.ctx().request_repaint_after(Duration::from_millis(100));
            return;
        }
        if !self.message.is_empty() {
            ui.label(&self.message);
        }
        let Some(list) = &self.result else { return };
        ui.label(
            RichText::new(format!("{}    слои образов", size(list.total)))
                .color(ACCENT)
                .size(27.),
        );
        ui.weak("Общие слои учтены один раз. Объём кэша отдельно. Отсутствие тега не означает, что образ не нужен.");
        egui::ScrollArea::vertical().show(ui, |ui| {
            ui.heading(format!("Образы · {}", list.images.len()));
            for image in &list.images {
                egui::Frame::new()
                    .fill(CARD)
                    .inner_margin(12)
                    .corner_radius(10.)
                    .show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        ui.strong(if image.tags.is_empty() {
                            "Без тега".into()
                        } else {
                            image.tags.join(", ")
                        });
                        ui.label(&image.id);
                        let bytes =
                            |n: Option<u64>| n.map(size).unwrap_or_else(|| "нет данных".into());
                        ui.horizontal_wrapped(|ui| {
                            ui.label(format!(
                                "Общие {}    Уникальные {}",
                                bytes(image.shared),
                                bytes(image.unique)
                            ));
                            if image.eligible() {
                                if ui.button("Не используется · Проверить удаление").clicked()
                                {
                                    self.pending = Some((image.id.clone(), image.tags.clone()));
                                }
                            } else {
                                ui.weak(if image.used {
                                    "Используется контейнером"
                                } else {
                                    "Только просмотр • несколько тегов или неполные данные"
                                });
                            }
                        });
                    });
            }
            ui.heading(format!(
                "Кэш сборки · {} · только просмотр",
                list.cache.len()
            ));
            for (id, n, shared, used) in &list.cache {
                ui.label(format!(
                    "{}    {}    {}    {id}",
                    size(*n),
                    if *shared {
                        "общий"
                    } else {
                        "отдельный"
                    },
                    if *used {
                        "используется"
                    } else {
                        "свободен"
                    }
                ));
            }
        });
        if let Some((id, tags)) = self.pending.clone() {
            egui::Modal::new(egui::Id::new("docker-review")).show(ui.ctx(),|ui|{
            ui.set_width(450.);
            ui.heading("Необратимо удалить один образ?");
            ui.label(tags.join(", "));
            ui.label(&id);
            ui.label("Образ не привязан к контейнерам, включая остановленные. Будет повторная проверка. Корзины нет. Для восстановления нужен реестр или исходники.");
            ui.horizontal(|ui|{
                if ui.button("Отмена").clicked(){self.pending=None}
                if ui.button("Удалить безвозвратно").clicked(){
                    self.pending=None;
                    self.task=Some(thread::spawn(move||{
                        let message=match docker::delete_confirmed(&id,&tags){Ok(())=>format!("Удалён {id}"),Err(e)=>e};
                        (message,docker::local())
                    }));
                }
            });
        });
        }
    }
}
