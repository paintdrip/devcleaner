use super::{ACCENT, CARD, MUTED};
use devcleaner::{size, Project};
use eframe::egui::{self, vec2, Align2, Color32, FontId, Rect, Sense, Stroke, Ui};

const COLORS: [Color32; 3] = [
    ACCENT,
    Color32::from_rgb(155, 140, 255),
    Color32::from_rgb(255, 183, 99),
];
const TRACK: Color32 = Color32::from_rgb(44, 54, 72);

pub fn category(path: &std::path::Path) -> usize {
    match path.file_name().and_then(|n| n.to_str()) {
        Some("node_modules" | "vendor") => 0,
        Some("__pycache__" | ".vite") => 2,
        _ => 1,
    }
}

pub fn dashboard(ui: &mut Ui, rows: &[&Project]) {
    let mut groups = [0u64; 3];
    for p in rows {
        for (path, bytes) in &p.items {
            let group = match p.kind {
                "" => category(path),
                "Python venv" => 0,
                _ => 2,
            };
            groups[group] += *bytes;
        }
    }
    let total = groups.iter().sum::<u64>();
    ui.columns(2, |cols| {
        for (i, col) in cols.iter_mut().enumerate() {
            let (r, _) = col.allocate_exact_size(vec2(col.available_width(), 198.), Sense::hover());
            let paint = col.painter_at(r);
            paint.rect_filled(r, 16., CARD);
            let at = |x, y| r.min + vec2(x, y);
            let label = |x, y, align, text: &str, font, color| {
                paint.text(at(x, y), align, text, FontId::proportional(font), color);
            };
            let left = Align2::LEFT_CENTER;
            let right = Align2::RIGHT_CENTER;
            let white = Color32::from_gray(237);
            if i == 0 {
                label(20., 24., left, "Объём по категориям", 17., white);
                let center = at(88., 113.);
                paint.circle_stroke(center, 57., Stroke::new(13.0_f32, TRACK));
                let mut start = -std::f32::consts::FRAC_PI_2;
                for (j, bytes) in groups.into_iter().enumerate() {
                    let span = std::f32::consts::TAU * bytes as f32 / total.max(1) as f32;
                    if span > 0. {
                        let points = (0..=100)
                            .map(|k| {
                                let a = start + (span - 0.045f32.min(span * 0.1)) * k as f32 / 100.;
                                center + vec2(a.cos(), a.sin()) * 57.
                            })
                            .collect();
                        paint.add(egui::Shape::line(points, Stroke::new(13.0_f32, COLORS[j])));
                    }
                    start += span;
                    let y = 73. + j as f32 * 39.;
                    paint.circle_filled(at(181., y), 5., COLORS[j]);
                    label(
                        195.,
                        y,
                        left,
                        ["Зависимости", "Сборки", "Кэш"][j],
                        14.,
                        white,
                    );
                    label(r.width() - 18., y, right, &size(bytes), 14., COLORS[j]);
                }
                label(88., 105., Align2::CENTER_CENTER, &size(total), 16., white);
                label(88., 126., Align2::CENTER_CENTER, "всего", 12., MUTED);
            } else {
                label(20., 24., left, "Самые объёмные проекты", 17., white);
                let max = rows.first().map_or(0, |p| p.bytes());
                if max == 0 {
                    label(20., 98., left, "Нет данных для сравнения", 14., MUTED);
                }
                for (j, p) in rows.iter().take(4).filter(|p| p.bytes() > 0).enumerate() {
                    let y = 57. + 36. * j as f32;
                    let name = p.path.file_name().unwrap_or_default().to_string_lossy();
                    let short: String = name.chars().take(24).collect();
                    label(20., y, left, &short, 14., white);
                    label(r.width() - 20., y, right, &size(p.bytes()), 13., MUTED);
                    let bar = |fraction| {
                        Rect::from_min_size(
                            at(20., y + 12.),
                            vec2((r.width() - 40.) * fraction, 5.),
                        )
                    };
                    paint.rect_filled(bar(1.), 3., TRACK);
                    paint.rect_filled(bar(p.bytes() as f32 / max as f32), 3., COLORS[j % 3]);
                    col.interact(
                        Rect::from_min_max(at(16., y - 12.), at(r.width() - 16., y + 20.)),
                        col.id().with(j),
                        Sense::hover(),
                    )
                    .on_hover_text(p.path.display().to_string());
                }
            }
        }
    });
}
