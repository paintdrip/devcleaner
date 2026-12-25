use super::studio::*;
use super::{ACCENT, CARD, MUTED};
use crate::i18n::tr;
use devcleaner::{size, Project};
use eframe::egui::{self, vec2, Align2, Color32, FontId, Rect, Sense, Stroke, Ui};
const COLORS: [Color32; 3] = [ACCENT, LILAC, GOLD];
pub fn category(path: &std::path::Path) -> usize {
    match path.file_name().and_then(|n| n.to_str()) {
        Some("node_modules" | "vendor") => 0,
        Some("__pycache__" | ".vite") => 2,
        _ => 1,
    }
}

pub fn identity(p: &Project) -> &std::path::PathBuf {
    if p.kind.is_empty() {
        &p.path
    } else {
        p.items.first().map_or(&p.path, |i| &i.0)
    }
}
pub enum Jump {
    Category(usize),
    Project(std::path::PathBuf),
}

pub fn group(p: &Project, path: &std::path::Path) -> usize {
    match p.kind {
        "" => category(path),
        "Python venv" => 0,
        _ => 2,
    }
}
pub fn dashboard(ui: &mut Ui, rows: &[&Project]) -> Option<Jump> {
    let mut groups = [0u64; 3];
    for p in rows {
        for (path, n) in &p.items {
            groups[group(p, path)] += n
        }
    }
    let total = groups.iter().sum::<u64>();
    let mut jump = None;
    let wide = ui.available_width() >= 855.;
    let height = if wide { 240. } else { 446. };
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    let p = ui.painter_at(r);
    p.rect_filled(r, 18., CARD);
    p.rect_stroke(r, 18., Stroke::new(1.0_f32, EDGE), egui::StrokeKind::Inside);
    let w = if wide { r.width() * 0.54 } else { r.width() };
    let at = |x, y| r.min + vec2(x, y);
    let small = FontId::proportional(14.);
    let mid = Align2::CENTER_CENTER;
    let left = Align2::LEFT_CENTER;
    let right = Align2::RIGHT_CENTER;
    let white = INK;
    let c = at(115., 119.);
    let tau = std::f32::consts::TAU;
    let origin = -tau / 4.;
    let mut start = origin;
    let cursor = ui.input(|s| s.pointer.hover_pos());
    for i in 0..72 {
        let a = tau * i as f32 / 72.;
        let v = vec2(a.cos(), a.sin());
        p.line_segment(
            [c + v * 91., c + v * (if i % 6 == 0 { 97. } else { 94. })],
            Stroke::new(1.0_f32, if i % 6 == 0 { MUTED } else { EDGE }),
        );
    }
    p.circle_stroke(c, 74., Stroke::new(20.0_f32, EDGE));
    let ring = ui
        .interact(
            Rect::from_center_size(c, vec2(178., 178.)),
            ui.id().with("ring"),
            Sense::click(),
        )
        .on_hover_cursor(egui::CursorIcon::PointingHand);
    let x = if w < 440. { 211. } else { 233. };
    p.text(at(x, 39.), left, tr("По категориям"), font(ui, 17.), white);
    for (i, n) in groups.iter().enumerate() {
        let ratio = *n as f32 / total.max(1) as f32;
        let angle = tau * ratio;
        let y = 84. + i as f32 * 49.;
        let bounds = Rect::from_min_max(at(x - 9., y - 20.), at(w - 14., y + 20.));
        let entry = ui
            .interact(bounds, ui.id().with(("legend", i)), Sense::click())
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        let arc = cursor.is_some_and(|pos| {
            let v = pos - c;
            let a = (v.angle() - origin).rem_euclid(tau) + origin;
            (58.0..90.).contains(&v.length()) && a >= start && a < start + angle
        });
        let hover = arc || entry.hovered() || entry.has_focus();
        if hover {
            p.rect_filled(bounds, 9., EDGE);
        }
        if ratio > 0. {
            let gap = if ratio < 1. {
                0.036_f32.min(angle * 0.15)
            } else {
                0.
            };
            let pts = (0..=140)
                .map(|k| {
                    let a = start + gap / 2. + (angle - gap) * k as f32 / 140.;
                    c + vec2(a.cos(), a.sin()) * 74.
                })
                .collect();
            p.add(egui::Shape::line(
                pts,
                Stroke::new(if hover { 24.0_f32 } else { 20.0_f32 }, COLORS[i]),
            ));
        }
        start += angle;
        if entry.clicked() || (arc && ring.clicked()) {
            jump = Some(Jump::Category(i))
        }
        p.circle_filled(at(x + 5., y), 5., COLORS[i]);
        p.text(
            at(x + 19., y),
            left,
            [tr("Зависимости"), tr("Сборки"), tr("Кэш")][i],
            small.clone(),
            INK,
        );
        if w > 503. {
            p.text(
                at(w - 126., y),
                right,
                format!("{:.0}%", ratio * 100.),
                FontId::proportional(13.),
                MUTED,
            );
        }
        p.text(at(w - 25., y), right, size(*n), font(ui, 14.), INK);
    }
    let total_label = size(total);
    let (digits, unit) = total_label.split_once(' ').unwrap_or((&total_label, ""));
    p.text(
        c - vec2(0., 11.),
        mid,
        digits,
        font(ui, if digits.len() > 5 { 27. } else { 33. }),
        white,
    );
    p.text(c + vec2(0., 20.), mid, unit, small.clone(), MUTED);
    let offset = if wide { at(w, 0.) } else { at(0., 230.) };
    let width = if wide { r.width() - w } else { w };
    let xy = |x, y| offset + vec2(x, y);
    if wide {
        p.line_segment([xy(0., 25.), xy(0., 215.)], Stroke::new(1.0_f32, EDGE));
    }
    p.text(
        xy(27., if wide { 39. } else { 16. }),
        left,
        tr("Самые объёмные"),
        font(ui, 17.),
        INK,
    );
    let max = rows.first().map_or(0, |p| p.bytes());
    if max == 0 {
        p.text(
            xy(27., 100.),
            left,
            tr("Нет данных для сравнения"),
            small.clone(),
            MUTED,
        );
    }
    for (j, project) in rows.iter().filter(|v| v.bytes() > 0).take(4).enumerate() {
        let y = if wide { 77. } else { 54. } + j as f32 * 39.;
        let rect = Rect::from_min_max(xy(18., y - 15.), xy(width - 18., y + 22.));
        let response = ui
            .interact(rect, ui.id().with(("top", j)), Sense::click())
            .on_hover_text(identity(project).display().to_string())
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        if response.hovered() || response.has_focus() {
            p.rect_filled(rect, 7., EDGE);
        }
        if response.clicked() {
            jump = Some(Jump::Project(identity(project).clone()))
        }
        let name = identity(project)
            .file_name()
            .unwrap_or_default()
            .to_string_lossy();
        p.with_clip_rect(Rect::from_min_max(rect.min, xy(width - 122., y + 12.)))
            .text(xy(28., y), left, name, small.clone(), INK);
        p.text(
            xy(width - 29., y),
            right,
            size(project.bytes()),
            font(ui, 14.),
            INK,
        );
        let track = |x: f32, n: f32| Rect::from_min_size(xy(28. + x, y + 13.), vec2(n, 5.));
        p.rect_filled(track(0., width - 56.), 3., EDGE);
        let mut parts = [0u64; 3];
        for (path, n) in &project.items {
            parts[group(project, path)] += n;
        }
        let mut x = 0.;
        for i in 0..3 {
            let length = parts[i] as f32 / max as f32 * (width - 56.);
            if length > 0.5 {
                p.rect_filled(track(x, length), 2., COLORS[i]);
            }
            x += length;
        }
    }
    jump
}
