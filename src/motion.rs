use super::*;

#[derive(Default)]
pub struct Motion {
    changes: Vec<Change>,
    pub reveal: bool,
    pub reduced: bool,
    pub capsule: Option<Instant>,
}
#[derive(Clone, Copy)]
pub enum Kind {
    Enter,
    Finish,
    Remove,
}
struct Change {
    uid: String,
    slot: usize,
    filter: usize,
    at: Instant,
    kind: Kind,
    subtitle: Option<String>,
}
pub struct Row {
    pub index: usize,
    pub enter: f32,
    exit: Option<(Kind, f32, Option<String>)>,
}
fn ease(t: f32) -> f32 {
    let x = t.clamp(0., 1.);
    x * x * (3. - 2. * x)
}
impl Motion {
    pub fn start(&mut self, e: &Entry, slot: usize, filter: usize, kind: Kind) {
        self.changes.retain(|c| c.uid != e.uid);
        if !self.reduced && std::env::var_os("MIST_REDUCE_MOTION").is_none() {
            self.changes.push(Change {
                uid: e.uid.clone(),
                slot,
                filter,
                kind,
                subtitle: e
                    .pending()
                    .map(|t| format!("{} 提醒", stamp(t)))
                    .or_else(|| {
                        e.progress
                            .last()
                            .filter(|_| !e.done)
                            .map(|p| format!("AI · {}", p.state()))
                    }),
                at: Instant::now(),
            });
        }
    }
    pub fn rows(&mut self, ui: &Ui, b: &Book, v: &[usize]) -> Vec<Row> {
        let mut rows: Vec<_> = v
            .iter()
            .map(|&index| Row {
                index,
                enter: 1.,
                exit: None,
            })
            .collect();
        self.changes.retain(|c| {
            let t = c.at.elapsed().as_secs_f32()
                / match c.kind {
                    Kind::Finish => 0.36,
                    Kind::Remove => 0.23,
                    Kind::Enter => 0.26,
                };
            if t >= 1. || c.filter != b.filter {
                return false;
            }
            let Some(index) = b.items.iter().position(|e| e.uid == c.uid) else {
                return false;
            };
            match c.kind {
                Kind::Enter => {
                    if let Some(r) = rows.iter_mut().find(|r| r.index == index) {
                        r.enter = 1. - (1. - t).powi(3)
                    }
                }
                _ => {
                    rows.retain(|r| r.index != index);
                    rows.insert(
                        c.slot.min(rows.len()),
                        Row {
                            index,
                            enter: 1.,
                            exit: Some((c.kind, t, c.subtitle.clone())),
                        },
                    );
                }
            }
            ui.ctx().request_repaint();
            true
        });
        rows
    }
}
impl Row {
    pub fn finishing(&self) -> bool {
        matches!(self.exit, Some((Kind::Finish, _, _)))
    }

    pub fn paint_exit(&self, ui: &mut Ui, b: &Book) -> bool {
        let e = &b.items[self.index];
        let Some((kind, t, ref subtitle)) = self.exit else {
            return false;
        };
        let finish = matches!(kind, Kind::Finish);
        let collapse = if finish {
            ease((t - 0.49) / 0.51)
        } else {
            ease((t - 0.12) / 0.88)
        };
        let alpha = 1. - if finish { collapse } else { ease(t / 0.8) };
        let c = colors(ui);
        let h = if subtitle.is_some() { 65. } else { 52. };
        let (_, r) = ui.allocate_space(vec2(348., h * (1. - collapse)));
        if !ui.is_rect_visible(r) {
            return true;
        }
        let clip = ui.clip_rect();
        ui.set_clip_rect(r.intersect(clip));
        let x = 30. - if finish { 0. } else { 32. * ease(t) };
        let y = r.center().y;
        let o = pos2(x, y);
        let p = ui.painter();
        let text_y = y - if h > 52. { 10. } else { 0. };
        let left = x + 21. + if e.star { 19. } else { 0. };
        let mut right = 354.;
        if let Some(sub) = subtitle {
            label(
                ui,
                x + 21.,
                y + 12.,
                12.5,
                c.accent.gamma_multiply(alpha * (1. - ease(t * 2.))),
                sub,
            );
        }
        if e.star {
            label(ui, x + 21., text_y, 15., c.soft.gamma_multiply(alpha), "★");
        }
        if e.tag > 0 && b.filter == 0 {
            right = p
                .text(
                    pos2(x + 324., text_y),
                    Align2::RIGHT_CENTER,
                    &b.tags[e.tag - 1],
                    FontId::proportional(12.5),
                    c.soft.gamma_multiply(alpha),
                )
                .left()
                - 12.;
        }
        if finish {
            let a = ease(t / 0.36);
            let pulse = (a * std::f32::consts::PI).sin();
            p.circle_stroke(
                o,
                10. + 8. * a,
                Stroke::new(1.6, c.accent.gamma_multiply((1. - a) * 0.45)),
            );
            p.circle_filled(o, 10. + 1.7 * pulse, c.accent.gamma_multiply(alpha));
            let mid = o + vec2(-1., 3.);
            p.add(Shape::line(
                vec![o + vec2(-4., 0.), mid, mid + vec2(5., -6.) * a],
                Stroke::new(1.7, Color32::WHITE.gamma_multiply(alpha)),
            ));
        } else {
            p.circle_stroke(o, 9.5, Stroke::new(1.6, c.ring.gamma_multiply(alpha)));
        }
        let mut job = text::LayoutJob::simple_singleline(
            e.text.lines().next().unwrap_or_default().into(),
            FontId::proportional(15.),
            c.soft.gamma_multiply(alpha),
        );
        job.wrap.max_rows = 1;
        job.wrap.max_width = right - left;
        job.wrap.break_anywhere = true;
        let g = ui.fonts(|f| f.layout_job(job));
        let w = g.size().x;
        p.galley(pos2(left, text_y - g.size().y / 2.), g, c.soft);
        if finish || e.done {
            p.hline(
                left..=left + w * if finish { ease((t - 0.08) / 0.47) } else { 1. },
                text_y,
                Stroke::new(1.2, c.soft.gamma_multiply(alpha)),
            );
        }
        ui.set_clip_rect(clip);
        true
    }
}
