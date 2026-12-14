use eframe::egui::*;

#[derive(Clone, Copy)]
pub struct Palette {
    pub ink: Color32,
    pub soft: Color32,
    pub paper: Color32,
    pub fill: Color32,
    pub line: Color32,
    pub accent: Color32,
    pub red: Color32,
    pub ring: Color32,
    pub raised: Color32,
}
pub fn colors(ui: &Ui) -> Palette {
    let rgb = Color32::from_rgb;
    if ui.visuals().dark_mode {
        Palette {
            ink: rgb(245, 245, 247),
            soft: rgb(171, 171, 180),
            paper: rgb(30, 30, 32),
            fill: rgb(48, 48, 52),
            line: rgb(59, 59, 63),
            accent: rgb(82, 163, 255),
            red: rgb(255, 103, 97),
            ring: rgb(133, 133, 141),
            raised: rgb(91, 91, 96),
        }
    } else {
        Palette {
            ink: rgb(28, 28, 30),
            soft: rgb(106, 106, 114),
            paper: Color32::WHITE,
            fill: rgb(242, 242, 245),
            line: rgb(230, 230, 234),
            accent: rgb(0, 105, 218),
            red: rgb(202, 45, 46),
            ring: rgb(172, 172, 180),
            raised: Color32::WHITE,
        }
    }
}
pub fn title(ui: &Ui, t: &str) {
    ui.painter().text(
        pos2(21., 32.),
        Align2::LEFT_CENTER,
        t,
        FontId::new(25., FontFamily::Name("heading".into())),
        colors(ui).ink,
    );
}
pub fn segments(
    ui: &mut Ui,
    r: Rect,
    labels: &[&str],
    selected: usize,
    key: &str,
) -> Option<usize> {
    let c = colors(ui);
    let w = (r.width() - 4.) / labels.len() as f32;
    ui.painter().rect_filled(r, 10, c.fill);
    let offset = ui
        .ctx()
        .animate_value_with_time(Id::new(key), selected as f32, 0.15);
    let thumb = rect(r.left() + 2. + w * offset, r.top() + 2., w, r.height() - 4.);
    ui.painter().rect_filled(
        thumb.translate(vec2(0., 1.)).expand(0.6),
        8,
        Color32::from_black_alpha(19),
    );
    ui.painter().rect_filled(thumb, 8, c.raised);
    let mut result = None;
    for (i, t) in labels.iter().enumerate() {
        let b = rect(
            r.left() + 2. + w * i as f32,
            r.top() + 2.,
            w,
            r.height() - 4.,
        );
        let a = hit(ui, b, "");
        if i > 0 && i != selected && i != selected + 1 {
            ui.painter().vline(
                b.left(),
                b.top() + 7. ..=b.bottom() - 7.,
                Stroke::new(1., c.ring.gamma_multiply(0.45)),
            );
        }
        let font = if i == selected {
            FontId::new(13., FontFamily::Name("heading".into()))
        } else {
            FontId::proportional(13.)
        };
        ui.painter().text(
            b.center(),
            Align2::CENTER_CENTER,
            *t,
            font,
            if a.hovered() && i != selected {
                c.accent
            } else {
                c.ink
            },
        );
        if a.clicked() {
            result = Some(i)
        }
    }
    result
}
pub fn rect(x: f32, y: f32, w: f32, h: f32) -> Rect {
    Rect::from_min_size(pos2(x, y), vec2(w, h))
}
pub fn label(ui: &Ui, x: f32, y: f32, size: f32, c: Color32, t: impl ToString) {
    ui.painter().text(
        pos2(x, y),
        Align2::LEFT_CENTER,
        t,
        FontId::proportional(size),
        c,
    );
}
pub fn hit(ui: &mut Ui, r: Rect, tip: &str) -> Response {
    let id = ui.next_auto_id();
    ui.skip_ahead_auto_ids(1);
    let a = ui
        .interact(r, id, Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);
    if tip.is_empty() {
        a
    } else {
        a.on_hover_text(tip)
    }
}
pub fn pill(ui: &mut Ui, r: Rect, t: &str, on: bool, c: Color32) -> bool {
    let a = hit(ui, r, "");
    let pal = colors(ui);
    ui.painter().rect_filled(
        r,
        14,
        if c == pal.red {
            if a.hovered() {
                c.gamma_multiply(0.12)
            } else {
                Color32::TRANSPARENT
            }
        } else if on {
            c
        } else if a.hovered() {
            pal.line
        } else {
            pal.fill
        },
    );
    ui.painter().text(
        r.center(),
        Align2::CENTER_CENTER,
        t,
        FontId::proportional(13.),
        if c == pal.red {
            c
        } else if on {
            Color32::WHITE
        } else {
            pal.ink
        },
    );
    a.clicked()
}
pub fn icon(ui: &mut Ui, x: f32, y: f32, k: &str, tip: &str, c: Color32) -> bool {
    let r = rect(x - 13., y - 13., 26., 26.);
    let a = hit(ui, r, tip);
    let p = ui.painter();
    let pal = colors(ui);
    if a.hovered() {
        p.circle_filled(
            r.center(),
            13.,
            if c == Color32::WHITE {
                Color32::from_black_alpha(26)
            } else {
                pal.line
            },
        );
    }
    let s = Stroke::new(1.55, c);
    let path = |v: &[(i8, i8)]| {
        p.add(Shape::line(
            v.iter()
                .map(|&(dx, dy)| pos2(x + dx as f32, y + dy as f32))
                .collect(),
            s,
        ))
    };
    match k {
        "settings" => {
            for (dy, dx) in [(-5., -2.), (0., 3.), (5., -3.)] {
                p.hline(x - 8. ..=x + 8., y + dy, s);
                p.circle(pos2(x + dx, y + dy), 2., pal.paper, s);
            }
        }
        "search" => {
            p.circle_stroke(pos2(x - 1.8, y - 1.8), 5.7, s);
            path(&[(2, 2), (8, 8)]);
        }
        "trash" => {
            path(&[(-7, -5), (7, -5)]);
            path(&[(-5, -4), (-4, 7), (4, 7), (5, -4)]);
            path(&[(-2, -7), (2, -7)]);
            path(&[(-2, -2), (-1, 4)]);
            path(&[(2, -2), (1, 4)]);
        }
        "clock" => {
            p.circle_stroke(pos2(x, y), 7.5, s);
            path(&[(0, -5), (0, 0), (4, 2)]);
        }
        "back" => {
            path(&[(3, -6), (-3, 0), (3, 6)]);
        }

        "pin" => {
            path(&[
                (-1, -7),
                (7, 1),
                (4, 1),
                (1, 4),
                (0, 7),
                (-7, 0),
                (-4, -1),
                (-1, -4),
                (-1, -7),
            ]);
            path(&[(-3, 3), (-7, 7)]);
        }
        "mini" => {
            p.rect_stroke(rect(x - 8., y - 4., 16., 8.), 4, s, StrokeKind::Middle);
        }
        "x" => {
            path(&[(-5, -5), (5, 5)]);
            path(&[(-5, 5), (5, -5)]);
        }
        "add" => {
            path(&[(-6, 0), (6, 0)]);
            path(&[(0, -6), (0, 6)]);
        }
        "down" => {
            path(&[(-5, -2), (0, 3), (5, -2)]);
        }
        "right" => {
            path(&[(-2, -5), (3, 0), (-2, 5)]);
        }
        "note" => {
            p.rect_stroke(rect(x - 6., y - 7., 12., 14.), 2, s, StrokeKind::Middle);
            path(&[(-3, -2), (3, -2)]);
            path(&[(-3, 2), (1, 2)]);
        }
        "task" => {
            p.circle_stroke(pos2(x, y), 7., s);
            path(&[(-3, 0), (-1, 2), (3, -2)]);
        }
        "send" => {
            path(&[(-5, -2), (0, -7), (5, -2)]);
            path(&[(0, -7), (0, 7)]);
        }
        "edit" => {
            path(&[(-6, 6), (-5, 2), (4, -7), (7, -4), (-2, 5), (-6, 6)]);
        }
        _ => {}
    }
    a.clicked()
}
pub fn check(ui: &mut Ui, x: f32, y: f32, done: bool) -> bool {
    let a = hit(
        ui,
        rect(x - 13., y - 13., 26., 26.),
        if done { "恢复待办" } else { "标为完成" },
    );
    let p = ui.painter();
    let o = pos2(x, y);
    let pal = colors(ui);
    if done {
        p.circle_filled(o, 10., pal.accent);
        p.add(Shape::line(
            vec![o + vec2(-4., 0.), o + vec2(-1., 3.), o + vec2(4., -3.)],
            Stroke::new(1.7, Color32::WHITE),
        ));
    } else {
        p.circle_stroke(
            o,
            9.5,
            Stroke::new(1.6, if a.hovered() { pal.accent } else { pal.ring }),
        );
        if a.hovered() {
            p.circle_filled(o, 5., pal.line);
        }
    }
    a.clicked()
}
