use super::*;
use crate::i18n::tr;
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
                .unwrap_or_else(|_| (String::new(), Err(tr("Сбой обращения к Docker").into())));
            self.message = msg;
            match out {
                Ok(data) => self.result = Some(data),
                Err(e) => {
                    self.result = None;
                    self.message.push_str(&format!(" {}", tr(&e)))
                }
            }
        }
        ui.horizontal_wrapped(|ui| {
            ui.heading("Docker");
            ui.colored_label(MUTED, docker::LOCAL);
            if ui
                .add_enabled(self.task.is_none(), egui::Button::new(tr("Обновить")))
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
            RichText::new(trf!(
                "{}    слои образов",
                "{}    image layers",
                size(list.total)
            ))
            .color(ACCENT)
            .size(27.),
        );
        ui.weak(tr("Общие слои учтены один раз. Объём кэша отдельно. Отсутствие тега не означает, что образ не нужен."));
        egui::ScrollArea::vertical().show(ui, |ui| {
            ui.heading(trf!("Образы · {}", "Images · {}", list.images.len()));
            for image in &list.images {
                egui::Frame::new()
                    .fill(CARD)
                    .inner_margin(12)
                    .corner_radius(10.)
                    .show(ui, |ui| {
                        ui.set_min_width(ui.available_width());
                        ui.strong(if image.tags.is_empty() {
                            tr("Без тега").into()
                        } else {
                            image.tags.join(", ")
                        });
                        ui.label(&image.id);
                        let bytes =
                            |n: Option<u64>| n.map(size).unwrap_or_else(|| tr("нет данных").into());
                        ui.horizontal_wrapped(|ui| {
                            ui.label(trf!(
                                "Общие {}    Уникальные {}",
                                "Shared {}    Unique {}",
                                bytes(image.shared),
                                bytes(image.unique)
                            ));
                            if image.eligible() {
                                if ui
                                    .button(tr("Не используется · Проверить удаление"))
                                    .clicked()
                                {
                                    self.pending = Some((image.id.clone(), image.tags.clone()));
                                }
                            } else {
                                ui.weak(if image.used {
                                    tr("Используется контейнером")
                                } else {
                                    tr("Только просмотр • несколько тегов или неполные данные")
                                });
                            }
                        });
                    });
            }
            ui.heading(trf!(
                "Кэш сборки · {} · только просмотр",
                "Build cache · {} · read only",
                list.cache.len()
            ));
            for (id, n, shared, used) in &list.cache {
                ui.label(format!(
                    "{}    {}    {}    {id}",
                    size(*n),
                    if *shared {
                        tr("общий")
                    } else {
                        tr("отдельный")
                    },
                    if *used {
                        tr("используется")
                    } else {
                        tr("свободен")
                    }
                ));
            }
        });
        if let Some((id, tags)) = self.pending.clone() {
            egui::Modal::new(egui::Id::new("docker-review")).show(ui.ctx(),|ui|{
            ui.set_width(450.);
            ui.heading(tr("Необратимо удалить один образ?"));
            ui.label(tags.join(", "));
            ui.label(&id);
            ui.label(tr("Образ не привязан к контейнерам, включая остановленные. Будет повторная проверка. Корзины нет. Для восстановления нужен реестр или исходники."));
            ui.horizontal(|ui|{
                if ui.button(tr("Отмена")).clicked(){self.pending=None}
                if ui.button(tr("Удалить безвозвратно")).clicked(){
                    self.pending=None;
                    let english = crate::i18n::english();
                    self.task=Some(thread::spawn(move||{
                        crate::i18n::set_english(english);
                        let message=match docker::delete_confirmed(&id,&tags){Ok(())=>trf!("Удалён {id}", "Removed {id}"),Err(e)=>tr(&e).to_owned()};
                        (message,docker::local())
                    }));
                }
            });
        });
        }
    }
}
