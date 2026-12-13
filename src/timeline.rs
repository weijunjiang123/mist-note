use super::*;
use chrono::{Days, NaiveDate};

#[derive(Default)]
pub(super) struct Timeline {
    pub date: Option<NaiveDate>,
    unknown: bool,
    copied: Option<Instant>,
}
impl Timeline {
    pub fn open(&mut self) {
        self.date = Some(Local::now().date_naive());
        self.unknown = false;
        self.copied = None;
    }
    fn select(&mut self, d: NaiveDate) {
        self.date = Some(d);
        self.unknown = false;
        self.copied = None;
    }
}
fn monday(d: NaiveDate) -> NaiveDate {
    d - Days::new(d.weekday().num_days_from_monday() as u64)
}
fn center(ui: &Ui, x: f32, y: f32, t: impl ToString, size: f32, c: Color32) {
    ui.painter().text(
        pos2(x, y),
        Align2::CENTER_CENTER,
        t,
        FontId::proportional(size),
        c,
    );
}
fn report(b: &Book, date: Option<NaiveDate>, ids: &[usize]) -> String {
    let mut out = format!(
        "{} · 完成 {} 项",
        date.map(|d| d.to_string())
            .unwrap_or_else(|| "日期未知".into()),
        ids.len()
    );
    for &i in ids {
        let e = &b.items[i];
        out.push_str("\n- ");
        if let Some(t) = e.finished() {
            out.push_str(&format!("{} ", t.format("%H:%M")))
        }
        if e.tag > 0 {
            out.push_str(&format!("[{}] ", b.tags[e.tag - 1]))
        }
        out.push_str(&e.text.replace('\n', "\n  "));
    }
    out
}
impl Mist {
    pub(super) fn history(&mut self, ui: &mut Ui, esc: bool) {
        let c = colors(ui);
        let today = Local::now().date_naive();
        let t = &mut self.timeline;
        drag(ui, rect(0., 0., 239., 56.));
        title(ui, "时间轴");
        if icon(ui, 348., 31., "x", "返回清单  Esc", c.soft) || esc {
            t.date = None;
            return;
        }
        if pill(ui, rect(259., 17., 60., 29.), "今天", false, c.soft) {
            t.open()
        }
        let mut date = t.date.unwrap();
        if icon(ui, 291., 76., "back", "上一周", c.soft)
            || ui.input(|i| i.key_pressed(Key::ArrowLeft))
        {
            if let Some(d) = date.checked_sub_days(Days::new(7)) {
                t.select(d)
            }
        }
        if monday(date) < monday(today) {
            if icon(ui, 344., 76., "right", "下一周", c.soft)
                || ui.input(|i| i.key_pressed(Key::ArrowRight))
            {
                t.select((date + Days::new(7)).min(today))
            }
        } else {
            center(ui, 344., 75., "›", 22., c.ring)
        }
        date = t.date.unwrap();
        let first = monday(date);
        let mut counts = [0usize; 7];
        let mut unknown = 0;
        for e in self.b.items.iter().filter(|e| e.completed()) {
            if let Some(time) = e.finished() {
                let offset = (time.date_naive() - first).num_days();
                if (0..7).contains(&offset) {
                    counts[offset as usize] += 1
                }
            } else {
                unknown += 1
            }
        }
        if unknown == 0 {
            t.unknown = false
        }
        label(
            ui,
            21.,
            76.,
            14.,
            c.ink,
            format!("{}年{}月", date.year(), date.month()),
        );
        label(
            ui,
            129.,
            76.,
            13.,
            c.soft,
            format!(
                "{}完成 {} 项",
                if first == monday(today) {
                    "本周"
                } else {
                    "该周"
                },
                counts.iter().sum::<usize>()
            ),
        );
        let max = *counts.iter().max().unwrap().max(&1) as f32;
        ui.painter()
            .rect_filled(rect(18., 99., 344., 99.), 16, c.fill);
        for (j, name) in ["一", "二", "三", "四", "五", "六", "日"]
            .into_iter()
            .enumerate()
        {
            let d = first + Days::new(j as u64);
            let x = 46. + j as f32 * 48.;
            let box_ = rect(x - 21., 104., 42., 89.);
            let active = d == date && !t.unknown;
            let hover = if d <= today {
                let a = hit(ui, box_, &format!("{} · 完成 {} 项", d, counts[j]));
                if a.clicked() {
                    t.select(d);
                }
                a.hovered()
            } else {
                false
            };
            if active || hover {
                ui.painter()
                    .rect_filled(box_, 12, if active { c.raised } else { c.line });
            }
            let ink = if active || d == today {
                c.accent
            } else if d > today {
                c.ring
            } else {
                c.ink
            };
            center(ui, x, 119., name, 12., if active { ink } else { c.soft });
            center(ui, x, 142., d.day(), 17., ink);
            let h = if counts[j] == 0 {
                3.
            } else {
                6. + 20. * counts[j] as f32 / max
            };
            ui.painter().rect_filled(
                rect(x - 6., 183. - h, 12., h),
                5,
                if counts[j] == 0 {
                    c.ring.gamma_multiply(0.42)
                } else if active {
                    c.accent
                } else {
                    c.accent.gamma_multiply(0.42)
                },
            );
        }
        let day = if t.unknown { None } else { t.date };
        let ids = self.b.day(day);
        let heading = match day {
            Some(d) if d == today => "今天".into(),
            Some(d) => format!("{}月{}日", d.month(), d.day()),
            None => "日期未知".into(),
        };
        label(
            ui,
            21.,
            224.,
            16.,
            c.ink,
            format!("{heading}  ·  {} 项", ids.len()),
        );
        if !ids.is_empty() {
            let copied = t
                .copied
                .is_some_and(|at| at.elapsed() < Duration::from_secs(2));
            if pill(
                ui,
                rect(269., 210., 90., 29.),
                if copied { "已复制" } else { "复制清单" },
                false,
                c.soft,
            ) {
                ui.ctx().copy_text(report(&self.b, day, &ids));
                t.copied = Some(Instant::now());
            }
        }
        let height = if unknown > 0 { 193. } else { 238. };
        if ids.is_empty() {
            center(ui, 190., 323., "这一天还没有完成记录", 15., c.soft);
            if let Some(d) = self
                .b
                .items
                .iter()
                .filter(|e| e.completed())
                .filter_map(|e| e.finished())
                .map(|v| v.date_naive())
                .max()
            {
                if pill(
                    ui,
                    rect(122., 352., 136., 32.),
                    "查看最近完成",
                    false,
                    c.soft,
                ) {
                    t.select(d)
                }
            }
        } else {
            ui.scope_builder(
                UiBuilder::new().max_rect(rect(13., 245., 353., height)),
                |ui| {
                    ui.spacing_mut().item_spacing = Vec2::ZERO;
                    ScrollArea::vertical()
                        .id_salt(("timeline", day))
                        .max_height(height)
                        .show_rows(ui, 57., ids.len(), |ui, range| {
                            for j in range {
                                let i = ids[j];
                                let e = &self.b.items[i];
                                let (_, r) = ui.allocate_space(vec2(345., 57.));
                                let y = r.center().y;
                                let a = hit(ui, r, "查看记录");
                                if a.hovered() {
                                    ui.painter().rect_filled(r, 11, c.fill);
                                }
                                let stamp = e
                                    .finished()
                                    .map(|d| d.format("%H:%M").to_string())
                                    .unwrap_or_else(|| "—".into());
                                center(ui, 43., y - 8., stamp, 13., c.soft);
                                let p = ui.painter();
                                if j > 0 {
                                    p.vline(82., y - 28.5..=y - 14., Stroke::new(1.4, c.line));
                                }
                                if j + 1 < ids.len() {
                                    p.vline(82., y - 2. ..=y + 28.5, Stroke::new(1.4, c.line));
                                }
                                p.circle_filled(
                                    pos2(82., y - 8.),
                                    6.,
                                    c.accent.gamma_multiply(0.17),
                                );
                                p.circle_filled(pos2(82., y - 8.), 3.4, c.accent);
                                short(ui, 101., y - 8., 242., &e.text, c.ink, false);
                                label(
                                    ui,
                                    101.,
                                    y + 13.,
                                    12.,
                                    c.soft,
                                    if e.tag == 0 {
                                        "无标签"
                                    } else {
                                        &self.b.tags[e.tag - 1]
                                    },
                                );
                                if a.clicked() {
                                    self.edit = Some((i, e.clone()))
                                }
                            }
                        });
                },
            );
        }
        if unknown > 0
            && pill(
                ui,
                rect(20., 452., 340., 34.),
                &if t.unknown {
                    "返回所选日期".into()
                } else {
                    format!("日期未知的历史任务  ·  {unknown} 项")
                },
                false,
                c.soft,
            )
        {
            t.unknown = !t.unknown;
            t.copied = None;
        }
    }
}
