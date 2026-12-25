use super::*;
use crate::i18n::tr;
use eframe::egui::{vec2, Align2, FontId, Painter, Pos2, Rect, Sense, Shape, Stroke};
pub const INK: Color32 = Color32::from_rgb(240, 245, 251);
pub const EDGE: Color32 = Color32::from_rgb(46, 55, 67);
pub const SIDE: Color32 = Color32::from_rgb(21, 27, 36);
pub const LILAC: Color32 = Color32::from_rgb(172, 154, 255);
pub const GOLD: Color32 = Color32::from_rgb(255, 191, 113);
const SOFT: Color32 = Color32::from_rgb(30, 61, 60);

pub fn theme(ctx: &egui::Context) {
    let mut defs = egui::FontDefinitions::default();
    let bold = egui::FontFamily::Name("Manrope Bold".into());
    for (key, family, data) in [
        (
            "medium",
            egui::FontFamily::Proportional,
            include_bytes!("../assets/Manrope-Medium.ttf").as_slice(),
        ),
        (
            "bold",
            bold.clone(),
            include_bytes!("../assets/Manrope-Bold.ttf").as_slice(),
        ),
    ] {
        defs.font_data
            .insert(key.into(), egui::FontData::from_static(data).into());
        let mut list = defs.families[&egui::FontFamily::Proportional].clone();
        list.insert(0, key.into());
        defs.families.insert(family, list);
    }
    ctx.set_fonts(defs);
    ctx.style_mut(|s| {
        let mut v = egui::Visuals::dark();
        v.window_fill = CARD;
        v.panel_fill = BG;
        v.extreme_bg_color = SIDE;
        v.window_stroke = Stroke::new(1.0_f32, EDGE);
        v.selection.bg_fill = SOFT;
        v.selection.stroke = Stroke::new(1.5_f32, ACCENT);
        v.hyperlink_color = ACCENT;
        v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, EDGE);
        v.widgets.noninteractive.fg_stroke.color = INK;
        for w in [
            &mut v.widgets.inactive,
            &mut v.widgets.hovered,
            &mut v.widgets.active,
            &mut v.widgets.open,
        ] {
            w.corner_radius = 9.into();
            w.bg_fill = Color32::from_rgb(37, 49, 60);
            w.weak_bg_fill = Color32::from_rgb(38, 48, 61);
            w.bg_stroke = Stroke::NONE;
            w.fg_stroke.color = INK;
        }
        v.widgets.hovered.weak_bg_fill = Color32::from_rgb(50, 66, 79);
        v.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, ACCENT);
        s.visuals = v;
        s.spacing.button_padding = vec2(14., 9.);
        s.spacing.item_spacing = vec2(10., 10.);
        s.spacing.icon_spacing = 8.;
        s.text_styles
            .insert(egui::TextStyle::Heading, FontId::new(23., bold));
        s.text_styles
            .insert(egui::TextStyle::Body, FontId::proportional(14.));
        s.text_styles
            .insert(egui::TextStyle::Button, FontId::proportional(14.));
    });
}
pub fn font(ui: &Ui, sz: f32) -> FontId {
    FontId::new(sz, egui::TextStyle::Heading.resolve(ui.style()).family)
}
pub fn title(ui: &Ui, s: impl Into<String>, sz: f32) -> RichText {
    RichText::new(s).font(font(ui, sz)).color(INK)
}
pub fn tile() -> egui::Frame {
    egui::Frame::new()
        .fill(CARD)
        .corner_radius(16.)
        .stroke(Stroke::new(1.0_f32, EDGE))
        .inner_margin(16)
}
pub fn mark(p: &Painter, c: Pos2, k: f32) {
    for (dy, color) in [
        (7., Color32::from_rgb(50, 144, 139)),
        (0., ACCENT),
        (-7., Color32::from_rgb(172, 253, 218)),
    ] {
        let y = c + vec2(0., dy * k);
        p.add(Shape::convex_polygon(
            vec![
                y + vec2(-15., 0.) * k,
                y + vec2(0., -7.5) * k,
                y + vec2(15., 0.) * k,
                y + vec2(0., 7.5) * k,
            ],
            color,
            Stroke::new(1.3_f32 * k, SIDE),
        ));
    }
}
pub fn icon(p: &Painter, c: Pos2, n: usize, color: Color32) {
    let stroke = Stroke::new(1.6_f32, color);
    let at = |x, y| c + vec2(x, y);
    let path = |a: &[(f32, f32)]| {
        p.add(Shape::line(
            a.iter().map(|(x, y)| at(*x, *y)).collect(),
            stroke,
        ));
    };
    let bx = |x, y, w, h| {
        p.rect_stroke(
            Rect::from_min_size(at(x, y), vec2(w, h)),
            2.,
            stroke,
            egui::StrokeKind::Inside,
        );
    };
    match n {
        0 => {
            for x in [-9., 1.] {
                for y in [-9., 1.] {
                    bx(x, y, 8., 8.)
                }
            }
        }
        1 => path(&[
            (-9., 6.),
            (-9., -7.),
            (-3., -7.),
            (0., -4.),
            (9., -4.),
            (9., 7.),
            (-9., 7.),
            (-9., 6.),
        ]),
        2 => {
            path(&[(-9., -4.), (0., -9.), (9., -4.), (0., 1.), (-9., -4.)]);
            for y in [0., 4.] {
                path(&[(-9., y), (0., y + 5.), (9., y)])
            }
        }
        3 | 8 => {
            let a = (0..35)
                .map(|i| {
                    let v = 3.3 + i as f32 * 0.16;
                    at(v.cos() * 8., v.sin() * 8.)
                })
                .collect();
            p.add(Shape::line(a, stroke));
            path(&[(-9., -7.), (-8., -1.), (-3., -3.)]);
            if n == 3 {
                path(&[(0., -5.), (0., 0.), (4., 2.)])
            }
        }
        4 => {
            p.circle_stroke(c, 6.6, stroke);
            p.circle_stroke(c, 2.4, stroke);
            for i in 0..8 {
                let a = std::f32::consts::FRAC_PI_4 * i as f32;
                let v = vec2(a.sin(), a.cos());
                p.line_segment([c + v * 6., c + v * 9.], stroke);
            }
        }
        5 => {
            path(&[
                (0., -9.),
                (8., -4.),
                (8., 5.),
                (0., 9.),
                (-8., 5.),
                (-8., -4.),
                (0., -9.),
            ]);
            path(&[(-8., -4.), (0., 1.), (8., -4.)]);
            path(&[(0., 1.), (0., 9.)])
        }
        6 => {
            bx(-9., -8., 18., 16.);
            path(&[(-5., -2.), (5., -2.)]);
            path(&[(-5., 3.), (2., 3.)])
        }
        7 => {
            path(&[(-6., -4.), (-5., 8.), (5., 8.), (6., -4.)]);
            path(&[(-9., -5.), (9., -5.)]);
            path(&[(-3., -8.), (3., -8.)]);
            for x in [-2., 2.] {
                path(&[(x, -2.), (x, 5.)])
            }
        }
        _ => path(&[(-2., -4.), (2., 0.), (-2., 4.)]),
    }
}
pub fn nav(ui: &mut Ui, n: usize, label: &str, active: bool, slim: bool) -> bool {
    let (r, response) = ui.allocate_exact_size(vec2(ui.available_width(), 43.), Sense::click());
    let p = ui.painter();
    if active || response.hovered() || response.has_focus() {
        p.rect_filled(r, 10., if active { SOFT } else { EDGE });
    }
    let color = if active {
        ACCENT
    } else if response.hovered() {
        INK
    } else {
        MUTED
    };
    icon(
        p,
        if slim {
            r.center()
        } else {
            r.left_center() + vec2(23., 0.)
        },
        n,
        color,
    );
    if !slim {
        p.text(
            r.left_center() + vec2(46., 0.),
            Align2::LEFT_CENTER,
            label,
            if active {
                font(ui, 14.)
            } else {
                FontId::proportional(14.)
            },
            color,
        );
    }
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(label)
        .clicked()
}

pub fn welcome(ui: &mut Ui) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 224.), Sense::hover());
    let p = ui.painter_at(r);
    let c = r.center() + vec2(0., 16.);
    for x in -9..=9 {
        for y in -9..=9 {
            let d = vec2((x - y) as f32 * 18., (x + y) as f32 * 9.);
            if d.length() < 195. {
                p.circle_filled(c + d, 1.3, EDGE);
            }
        }
    }
    for i in (0..3).rev() {
        let z = c + vec2(0., i as f32 * 30. - 50.);
        let col = [ACCENT, LILAC, Color32::from_rgb(90, 120, 190)][i];
        let shape = |dy| {
            vec![
                z + vec2(-105., dy),
                z + vec2(0., dy - 48.),
                z + vec2(105., dy),
                z + vec2(0., dy + 48.),
            ]
        };
        for k in (0..=13).rev() {
            let fill = if k == 0 {
                col.gamma_multiply(0.52)
            } else {
                col.gamma_multiply(0.15)
            };
            p.add(Shape::convex_polygon(
                shape(k as f32),
                fill,
                Stroke::new(1.0_f32, if k == 0 || k == 13 { col } else { fill }),
            ));
        }
        for t in 0..3 {
            p.circle_filled(
                z + vec2(76. - t as f32 * 7., 20. + t as f32 * 3.2),
                1.8,
                col,
            );
        }
    }
    mark(&p, c - vec2(0., 50.), 1.8);
}
pub fn project_row(
    ui: &mut Ui,
    project: &devcleaner::Project,
    selected: usize,
    open: bool,
) -> bool {
    let wide = ui.available_width() > 710.;
    let (r, response) = ui.allocate_exact_size(vec2(ui.available_width(), 62.), Sense::click());
    let p = ui.painter_at(r);
    let at = |x, y| r.left_center() + vec2(x, y);
    let w = r.width();
    let left = Align2::LEFT_CENTER;
    let right = Align2::RIGHT_CENTER;
    if response.hovered() || response.has_focus() || open {
        p.rect_filled(r, 9., EDGE);
    }
    let stack = if project.kind.is_empty() {
        project.stack.as_str()
    } else {
        project.kind
    };
    let (abbr, clr) = match stack {
        "JS / TS" => ("JS", GOLD),
        "Rust" => ("RS", Color32::from_rgb(255, 144, 106)),
        "Python" | "Python venv" => ("Py", LILAC),
        "Go" => ("Go", Color32::from_rgb(111, 202, 255)),
        "PHP" => ("PHP", LILAC),
        "Gradle" | "Maven" => ("J", GOLD),
        _ => ("", ACCENT),
    };
    p.rect_filled(
        Rect::from_center_size(at(28., 0.), vec2(34., 34.)),
        9.,
        clr.gamma_multiply(0.14),
    );
    if abbr.is_empty() {
        icon(&p, at(28., 0.), 1, clr);
    } else {
        p.text(at(28., 0.), Align2::CENTER_CENTER, abbr, font(ui, 14.), clr);
    }
    let path = charts::identity(project);
    let clip = p.with_clip_rect(Rect::from_min_max(
        at(55., -30.),
        at(if wide { w * 0.49 } else { w - 135. }, 30.),
    ));
    clip.text(
        at(59., -9.),
        left,
        path.file_name().unwrap_or_default().to_string_lossy(),
        font(ui, 15.),
        INK,
    );
    clip.text(
        at(59., 11.),
        left,
        path.parent().unwrap_or(path).display().to_string(),
        FontId::proportional(12.),
        MUTED,
    );
    if wide {
        let count = project.items.len();
        let suffix = if selected == 0 {
            trf!("Папок: {count}", "Folders: {count}")
        } else {
            trf!(
                "Выбрано: {selected}/{count}",
                "Selected: {selected}/{count}"
            )
        };
        p.text(
            at(w * 0.51, 0.),
            left,
            suffix,
            FontId::proportional(13.),
            if selected == 0 { MUTED } else { ACCENT },
        );
        let age = match project.days() {
            Some(0) => tr("Сегодня").into(),
            Some(1) => tr("Вчера").into(),
            Some(n) => trf!("{n} дн. назад", "{n} days ago"),
            None => tr("Нет даты").into(),
        };
        p.text(
            at(w * 0.69, 0.),
            left,
            age,
            FontId::proportional(13.),
            MUTED,
        );
    }
    let compact_selection = !wide && selected > 0;
    p.text(
        at(w - 44., if compact_selection { -9. } else { 0. }),
        right,
        size(project.bytes()),
        font(ui, 15.),
        INK,
    );
    if compact_selection {
        p.text(
            at(w - 44., 11.),
            right,
            trf!("Выбрано: {selected}", "Selected: {selected}"),
            FontId::proportional(12.),
            ACCENT,
        );
    }
    let d = at(w - 19., 0.);
    if open {
        p.add(Shape::line(
            vec![d + vec2(-4., -2.), d + vec2(0., 2.), d + vec2(4., -2.)],
            Stroke::new(1.7_f32, ACCENT),
        ));
    } else {
        icon(&p, d, 9, MUTED);
    }
    response
        .on_hover_cursor(egui::CursorIcon::PointingHand)
        .on_hover_text(path.display().to_string())
        .clicked()
}
