use super::*;
use chrono::{NaiveDateTime, TimeZone};

#[derive(Default)]
pub(super) struct Tools {
    pub scope: Option<Scope>,
    pub query: String,
    pub focus: bool,
    pub trash_detail: Option<usize>,
    pub confirm: bool,
    pub picking: bool,
    when: String,
    invalid: bool,
    pub alert: bool,
    compact: bool,
}
fn local(t: i64) -> Option<chrono::DateTime<Local>> {
    Local.timestamp_opt(t, 0).single()
}
pub(super) fn stamp(t: i64) -> String {
    let Some(d) = local(t) else {
        return "时间无效".into();
    };
    let today = Local::now().date_naive();
    let fmt = if d.date_naive() == today {
        "今天 %H:%M"
    } else if Some(d.date_naive()) == today.succ_opt() {
        "明天 %H:%M"
    } else if d.year() == today.year() {
        "%m月%d日 %H:%M"
    } else {
        "%Y-%m-%d %H:%M"
    };
    d.format(fmt).to_string()
}
fn parse_time(s: &str, now: i64) -> Option<i64> {
    let dt = NaiveDateTime::parse_from_str(s.trim(), "%Y-%m-%d %H:%M").ok()?;
    let at = Local.from_local_datetime(&dt).single()?.timestamp();
    (at > now).then_some(at)
}
// Map lower-case matches back to original byte boundaries, including
// characters whose lower-case form expands to several code points.
fn excerpt<'a>(text: &'a str, q: &str) -> (&'a str, &'a str, &'a str, bool) {
    let query = q.to_lowercase();
    for term in query.split_whitespace() {
        for line in text.lines() {
            let folded = line.to_lowercase();
            if let Some(at) = folded.find(term) {
                let mut bytes = 0;
                let mut first = 0;
                let mut last = line.len();
                for (offset, c) in line.char_indices() {
                    if bytes <= at {
                        first = offset
                    }
                    bytes += c.to_lowercase().map(char::len_utf8).sum::<usize>();
                    if bytes >= at + term.len() {
                        last = offset + c.len_utf8();
                        break;
                    }
                }
                let before = &line[..first];
                let start = if before.chars().count() > 14 {
                    before.char_indices().rev().nth(5).map_or(0, |v| v.0)
                } else {
                    0
                };
                return (
                    &before[start..],
                    &line[first..last],
                    &line[last..],
                    start > 0,
                );
            }
        }
    }
    (text.lines().next().unwrap_or(""), "", "", false)
}
fn result_title(ui: &Ui, y: f32, text: &str, query: &str) {
    let c = colors(ui);
    let (lead, matched, tail, clipped) = excerpt(text, query);
    let mut job = text::LayoutJob::default();
    job.wrap.max_width = 300.;
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    for (part, highlight) in [
        (if clipped { "…" } else { "" }, false),
        (lead, false),
        (matched, true),
        (tail, false),
    ] {
        if part.is_empty() {
            continue;
        }
        job.append(
            part,
            0.,
            TextFormat {
                font_id: FontId::proportional(15.),
                color: if highlight { c.accent } else { c.ink },
                background: if highlight {
                    c.accent.gamma_multiply(0.1)
                } else {
                    Color32::TRANSPARENT
                },
                ..Default::default()
            },
        );
    }
    let g = ui.fonts(|f| f.layout_job(job));
    ui.painter()
        .galley(pos2(23., y - g.size().y / 2.), g, c.ink);
}
impl Mist {
    pub(super) fn browse(&mut self, scope: Scope) {
        self.tools.scope = Some(scope);
        self.tools.query.clear();
        self.tools.focus = scope == Scope::All;
        self.undo = None;
    }
    pub(super) fn library(&mut self, ui: &mut Ui, esc: bool) {
        let c = colors(ui);
        if let Some(i) = self.tools.trash_detail {
            self.trash_page(ui, i, esc);
            return;
        }
        drag(ui, rect(0., 0., 313., 58.));
        title(
            ui,
            match self.tools.scope {
                Some(Scope::Trash) => "回收站",
                Some(Scope::Scheduled) => "待提醒",
                _ => "查找",
            },
        );
        if icon(ui, 348., 31., "x", "返回清单  Esc", c.soft) || esc {
            self.tools.scope = None;
            self.tools.query.clear();
            return;
        }
        ui.painter()
            .rect_filled(rect(19., 66., 342., 40.), 12, c.fill);
        if icon(ui, 39., 86., "search", "输入关键词", c.soft) {
            self.tools.focus = true
        }
        let a = ui.put(
            rect(57., 74., 266., 24.),
            TextEdit::singleline(&mut self.tools.query)
                .id(Id::new("query"))
                .frame(false)
                .text_color(c.ink)
                .font(FontId::proportional(15.))
                .hint_text(RichText::new("搜索正文或标签").color(c.soft)),
        );
        if self.tools.focus {
            a.request_focus();
            self.tools.focus = false
        }
        if !self.tools.query.is_empty() && icon(ui, 340., 86., "x", "清除关键词", c.soft) {
            self.tools.query.clear();
            self.tools.focus = true
        }
        let options = [Scope::All, Scope::Scheduled, Scope::Trash];
        let selected = options
            .iter()
            .position(|s| Some(*s) == self.tools.scope)
            .unwrap();
        if let Some(j) = segments(
            ui,
            rect(19., 119., 342., 32.),
            &["全部", "待提醒", "回收站"],
            selected,
            "search-scope",
        ) {
            self.tools.scope = Some(options[j]);
        }
        let scope = self.tools.scope.unwrap();
        let q = &self.tools.query;
        let ids = self.b.search(scope, q);
        let count = ids.len();
        label(ui, 22., 174., 12.5, c.soft, format!("{count} 条记录"));
        if scope == Scope::Trash {
            label(ui, 214., 174., 12.5, c.soft, "点开可恢复或永久删除")
        }
        if count == 0 {
            let hint = if !q.trim().is_empty() {
                "没有匹配的记录"
            } else if scope == Scope::Trash {
                "回收站是空的"
            } else if scope == Scope::Scheduled {
                "在编辑记录时设置提醒"
            } else {
                "暂无记录"
            };
            ui.painter().text(
                pos2(190., 298.),
                Align2::CENTER_CENTER,
                hint,
                FontId::proportional(15.),
                c.soft,
            );
            return;
        }
        let mut open = if a.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
            ids.first().copied()
        } else {
            None
        };
        let area = rect(12., 190., 356., 300.);
        ui.scope_builder(UiBuilder::new().max_rect(area), |ui| {
            ui.spacing_mut().item_spacing = Vec2::ZERO;
            let mut scroll = ScrollArea::vertical()
                .id_salt(("results", scope))
                .max_height(area.height());
            if a.changed() {
                scroll = scroll.vertical_scroll_offset(0.)
            }
            scroll.show_rows(ui, 60., count, |ui, range| {
                for j in range {
                    let i = ids[j];
                    let e = &self.b.items[i];
                    let (_, r) = ui.allocate_space(vec2(346., 60.));
                    let y = r.center().y;
                    let a = hit(ui, r, "查看记录");
                    if a.hovered() {
                        ui.painter().rect_filled(r, 10, c.fill);
                    }
                    let tag = if e.tag == 0 {
                        "无标签"
                    } else {
                        &self.b.tags[e.tag - 1]
                    };
                    let info = if let Some(t) = e.deleted_at {
                        format!("{} 删除", stamp(t))
                    } else if let Some(t) = e.pending() {
                        format!("{} 提醒", stamp(t))
                    } else if e.done {
                        "已完成".into()
                    } else if e.memo {
                        "随记".into()
                    } else {
                        "待办".into()
                    };
                    result_title(ui, y - 10., &e.text, q);
                    label(ui, 23., y + 12., 12., c.soft, format!("{tag}   ·   {info}"));
                    ui.painter().text(
                        pos2(340., y),
                        Align2::CENTER_CENTER,
                        "›",
                        FontId::proportional(22.),
                        c.ring,
                    );
                    ui.painter()
                        .hline(23. ..=352., y + 29., Stroke::new(1., c.line));
                    if a.clicked() {
                        open = Some(i)
                    }
                }
            });
        });
        if let Some(i) = open {
            if scope == Scope::Trash {
                self.tools.trash_detail = Some(i);
                self.tools.confirm = false
            } else {
                self.edit = Some((i, self.b.items[i].clone()))
            }
        }
    }
    fn trash_page(&mut self, ui: &mut Ui, i: usize, esc: bool) {
        let c = colors(ui);
        drag(ui, rect(0., 0., 308., 58.));
        title(ui, "回收站");
        if icon(ui, 348., 30., "x", "返回", c.soft) || esc {
            if self.tools.confirm {
                self.tools.confirm = false
            } else {
                self.tools.trash_detail = None
            }
            return;
        }
        let e = &self.b.items[i];
        label(
            ui,
            22.,
            76.,
            13.,
            c.soft,
            format!("{} 移入回收站", stamp(e.deleted_at.unwrap())),
        );
        ui.scope_builder(
            UiBuilder::new().max_rect(rect(22., 110., 333., 242.)),
            |ui| {
                ScrollArea::vertical().max_height(242.).show(ui, |ui| {
                    ui.label(RichText::new(&e.text).size(16.).color(c.ink));
                });
            },
        );
        if self.tools.confirm {
            label(
                ui,
                22.,
                403.,
                14.,
                c.red,
                "永久删除这条记录？此操作无法撤销。",
            );
            if pill(ui, rect(22., 446., 90., 37.), "取消", false, c.soft) {
                self.tools.confirm = false
            }
            if pill(ui, rect(242., 446., 116., 37.), "确认永久删除", true, c.red) {
                self.undo = None;
                self.b.items.remove(i);
                self.tools.trash_detail = None;
                self.tools.confirm = false;
                self.dirty = Some(Instant::now());
                self.flush()
            }
        } else {
            if pill(ui, rect(22., 446., 92., 37.), "永久删除", true, c.red) {
                self.tools.confirm = true
            }
            if pill(ui, rect(255., 446., 103., 37.), "恢复记录", true, c.accent) {
                self.b.items[i].restore(Local::now().timestamp());
                self.tools.trash_detail = None;
                self.tools.scope = None;
                self.b.filter = 0;
                if self.b.items[i].done {
                    self.fold = false
                }
                self.dirty = Some(Instant::now());
                self.flush()
            }
        }
    }
    pub(super) fn picker(&mut self, ui: &mut Ui, esc: bool) {
        let c = colors(ui);
        drag(ui, rect(0., 0., 300., 55.));
        title(ui, "设置提醒");
        if icon(ui, 348., 31., "x", "返回编辑", c.soft) || esc {
            self.tools.picking = false;
            return;
        }
        let now = Local::now();
        let ts = now.timestamp();
        let e = &mut self.edit.as_mut().unwrap().1;
        label(ui, 22., 78., 14., c.soft, "快捷时间");
        let next = now
            .date_naive()
            .succ_opt()
            .and_then(|d| d.and_hms_opt(9, 0, 0))
            .and_then(|t| Local.from_local_datetime(&t).single())
            .map(|t| t.timestamp());
        for (j, (name, time)) in [
            ("10 分钟后", Some(ts + 600)),
            ("30 分钟后", Some(ts + 1800)),
            ("1 小时后", Some(ts + 3600)),
            ("明天 09:00", next),
        ]
        .iter()
        .enumerate()
        {
            if pill(
                ui,
                rect(
                    21. + (j % 2) as f32 * 175.,
                    99. + (j / 2) as f32 * 50.,
                    162.,
                    40.,
                ),
                name,
                false,
                c.soft,
            ) {
                if let Some(t) = time {
                    e.remind_at = Some(*t);
                    self.tools.picking = false;
                    return;
                }
            }
        }
        label(ui, 22., 225., 14., c.soft, "自定义时间（本地时间）");
        ui.painter()
            .rect_filled(rect(21., 248., 338., 48.), 12, c.fill);
        let input = ui.put(
            rect(33., 259., 312., 26.),
            TextEdit::singleline(&mut self.tools.when)
                .font(FontId::proportional(17.))
                .frame(false)
                .text_color(c.ink)
                .id(Id::new("date")),
        );
        if input.changed() {
            self.tools.invalid = false
        }
        if self.tools.invalid {
            label(
                ui,
                22.,
                318.,
                13.,
                c.red,
                "请输入有效的未来时间，如 2030-08-15 09:30",
            )
        } else {
            label(ui, 22., 318., 13., c.soft, "格式为 YYYY-MM-DD HH:MM")
        }
        label(
            ui,
            22.,
            365.,
            13.,
            c.soft,
            "应用运行时弹窗提醒，退出后下次打开补发。",
        );
        label(ui, 22., 389., 13., c.soft, "选择后请在编辑页保存。");
        if e.remind_at.is_some() && pill(ui, rect(20., 445., 95., 38.), "移除提醒", true, c.red)
        {
            e.remind_at = None;
            self.tools.picking = false
        }
        if pill(
            ui,
            rect(242., 445., 116., 38.),
            "使用此时间",
            true,
            c.accent,
        ) || (input.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)))
        {
            if let Some(t) = parse_time(&self.tools.when, ts) {
                e.remind_at = Some(t);
                self.tools.picking = false
            } else {
                self.tools.invalid = true
            }
        }
    }
    pub(super) fn alarm(&mut self, ui: &mut Ui) -> bool {
        let Some((at, i)) = self.b.next_alarm() else {
            return false;
        };
        let now = Local::now().timestamp();
        let ctx = ui.ctx().clone();
        if at > now {
            ctx.request_repaint_after(Duration::from_secs(at.saturating_sub(now).min(30) as u64));
            return false;
        }
        if !self.tools.alert {
            self.tools.alert = true;
            self.tools.compact = self.b.mini;
            if self.b.mini {
                self.toggle(&ctx)
            }
            ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
            ctx.send_viewport_cmd(ViewportCommand::WindowLevel(WindowLevel::AlwaysOnTop));
            ctx.send_viewport_cmd(ViewportCommand::RequestUserAttention(
                UserAttentionType::Critical,
            ));
            ctx.request_repaint();
        }
        let c = colors(ui);
        drag(ui, rect(0., 0., 380., 95.));
        title(ui, "到时间了");
        label(ui, 22., 73., 15., c.accent, stamp(at));
        let e = &mut self.b.items[i];
        ui.scope_builder(
            UiBuilder::new().max_rect(rect(22., 110., 334., 252.)),
            |ui| {
                ScrollArea::vertical()
                    .id_salt(("alarm", i))
                    .max_height(252.)
                    .show(ui, |ui| {
                        ui.label(RichText::new(&e.text).size(21.).color(c.ink));
                    });
            },
        );
        let snooze = pill(
            ui,
            rect(21., 381., 338., 42.),
            "10 分钟后再提醒",
            false,
            c.soft,
        );
        let done = !e.memo && pill(ui, rect(21., 438., 124., 43.), "标为完成", false, c.soft);
        let ack = pill(
            ui,
            if e.memo {
                rect(21., 438., 338., 43.)
            } else {
                rect(155., 438., 204., 43.)
            },
            "知道了",
            true,
            c.accent,
        );
        if snooze || done || ack {
            let next = snooze.then_some(now + 600);
            e.remind_at = next;
            e.set_done(done, now);
            if let Some((idx, draft)) = &mut self.edit {
                if *idx == i {
                    if draft.remind_at == Some(at) {
                        draft.remind_at = next
                    }
                    if done && !draft.memo {
                        draft.set_done(true, now);
                        draft.remind_at = None;
                        self.tools.picking = false;
                    }
                }
            }
            self.tools.alert = false;
            ctx.send_viewport_cmd(ViewportCommand::RequestUserAttention(
                UserAttentionType::Reset,
            ));
            ctx.send_viewport_cmd(ViewportCommand::WindowLevel(level(self.b.pin)));
            if self.tools.compact {
                self.toggle(&ctx)
            }
            self.dirty = Some(Instant::now());
            self.flush();
            ctx.request_repaint();
        }
        true
    }
}
impl Tools {
    pub fn pick(&mut self, t: Option<i64>) {
        self.invalid = false;
        self.when = t
            .and_then(local)
            .unwrap_or_else(|| Local::now() + chrono::Duration::hours(1))
            .format("%Y-%m-%d %H:%M")
            .to_string();
        self.picking = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn excerpts_preserve_text() {
        assert_eq!(
            excerpt("第一行\nGraphRAG 与 Rust 笔记", "rust"),
            ("GraphRAG 与 ", "Rust", " 笔记", false)
        );
        assert_eq!(excerpt("💡图谱", "图").1, "图");
        assert_eq!(excerpt("İstanbul", "i").1, "İ");
    }
    #[test]
    fn custom_alarms() {
        let t = parse_time("2031-01-15 09:30", 0).unwrap();
        assert_eq!(local(t).unwrap().format("%H:%M").to_string(), "09:30");
        assert!(parse_time("2031-01-15 09:30", t).is_none());
        assert!(parse_time("2031-02-29 08:00", 0).is_none());
        assert!(parse_time("invalid", 0).is_none());
    }
}
