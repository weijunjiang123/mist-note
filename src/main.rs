#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]
mod art;
mod icon;
mod motion;
mod settings;
mod tray;
use motion::Kind;
mod features;
mod timeline;
use art::*;
use chrono::{Datelike, Local};
use eframe::egui::*;
use features::{stamp, Tools};
use mist_note::model;
use model::*;
use std::time::{Duration, Instant};

fn size(mini: bool) -> Vec2 {
    if mini {
        vec2(288., 52.)
    } else {
        vec2(380., 506.)
    }
}
fn level(pin: bool) -> WindowLevel {
    if pin {
        WindowLevel::AlwaysOnTop
    } else {
        WindowLevel::Normal
    }
}
fn font_index(data: &[u8], preferred: u32, weight: u16) -> Option<u32> {
    (0..ttf_parser::fonts_in_collection(data).unwrap_or(1))
        .filter_map(|i| {
            let face = ttf_parser::Face::parse(data, i).ok()?;
            face.glyph_index('备')?;
            let sc = face
                .names()
                .into_iter()
                .filter(|n| n.name_id == ttf_parser::name_id::FAMILY)
                .filter_map(|n| n.to_string())
                .any(|name| name.ends_with(" SC") || name.contains("简体"));
            Some((
                i,
                (
                    !sc,
                    face.weight().to_number().abs_diff(weight),
                    i != preferred,
                ),
            ))
        })
        .min_by_key(|v| v.1)
        .map(|v| v.0)
}
fn fonts(ctx: &Context) {
    let mut f = FontDefinitions::default();
    for (path, index) in [
        ("C:/Windows/Fonts/msyh.ttc", 0),
        ("C:/Windows/Fonts/simhei.ttf", 0),
        ("/System/Library/Fonts/PingFang.ttc", 2),
        ("/System/Library/Fonts/STHeiti Light.ttc", 0),
        ("/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc", 2),
        ("/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc", 2),
        (
            "/usr/share/fonts/google-noto-sans-cjk-fonts/NotoSansCJK-Regular.ttc",
            2,
        ),
        ("/usr/share/fonts/truetype/wqy/wqy-zenhei.ttc", 0),
    ] {
        if let Ok(data) = std::fs::read(path) {
            let Some(index) = font_index(&data, index, 400) else {
                continue;
            };
            let mut font = FontData::from_owned(data);
            font.index = index;
            f.font_data.insert("zh".into(), font.into());
            for family in f.families.values_mut() {
                family.push("zh".into())
            }
            break;
        }
    }

    let mut heading = f.families[&FontFamily::Proportional].clone();
    for (path, index) in [
        ("C:/Windows/Fonts/msyhbd.ttc", 0),
        ("/System/Library/Fonts/PingFang.ttc", 10),
        ("/usr/share/fonts/opentype/noto/NotoSansCJK-Bold.ttc", 2),
        ("/usr/share/fonts/noto-cjk/NotoSansCJK-Bold.ttc", 2),
    ] {
        if let Ok(data) = std::fs::read(path) {
            let Some(index) = font_index(&data, index, 600) else {
                continue;
            };
            let mut font = FontData::from_owned(data);
            font.index = index;
            f.font_data.insert("semibold".into(), font.into());
            heading.insert(0, "semibold".into());
            break;
        }
    }
    f.families
        .insert(FontFamily::Name("heading".into()), heading);
    ctx.set_fonts(f);
    ctx.options_mut(|o| {
        o.zoom_with_keyboard = false;
        o.fallback_theme = Theme::Light;
    });
    ctx.set_theme(
        match std::env::args_os()
            .nth(1)
            .as_deref()
            .and_then(|v| v.to_str())
        {
            Some("--dark") => ThemePreference::Dark,
            Some("--light") => ThemePreference::Light,
            _ => ThemePreference::System,
        },
    );
    for theme in [Theme::Dark, Theme::Light] {
        ctx.style_mut_of(theme, |s| {
            s.visuals.selection.bg_fill = Color32::from_rgba_unmultiplied(0, 122, 255, 60);
            s.visuals.text_cursor.stroke.color = Color32::from_rgb(0, 122, 255);
        });
    }
}
fn main() -> eframe::Result {
    if std::env::args_os().nth(1).is_some_and(|s| s == "--mcp") {
        if mist_note::mcp::run(std::env::args_os().skip(2)).is_err() {
            std::process::exit(1)
        }
        return Ok(());
    }
    let loaded = dirs::data_local_dir()
        .ok_or(std::io::ErrorKind::NotFound.into())
        .and_then(|d| Store::open(d.join("MistNote")));
    let (store, b, error) = match loaded {
        Ok((s, b)) => (Some(s), b, None),
        Err(_) if tray::reopen() => return Ok(()),
        Err(e) => (None, Book::default(), Some(e.to_string())),
    };
    let viewport = ViewportBuilder::default()
        .with_icon(IconData {
            rgba: icon::pixels(64),
            width: 64,
            height: 64,
        })
        .with_inner_size(size(b.mini))
        .with_decorations(false)
        .with_transparent(true)
        .with_resizable(false)
        .with_window_level(level(b.pin));
    eframe::run_native(
        "雾笺 · Mist",
        eframe::NativeOptions {
            viewport,
            ..Default::default()
        },
        Box::new(move |cc| {
            fonts(&cc.egui_ctx);
            let settings = settings::Settings::new(cc, store.as_ref());
            let fold = !settings.prefs.expand_completed;
            let mut motion = motion::Motion::default();
            motion.reduced = settings.prefs.reduced;
            Ok(Box::new(Mist {
                settings,
                store,
                b,
                error,
                edit: None,
                tags: None,
                undo: None,
                motion,
                tools: Tools::default(),
                timeline: timeline::Timeline::default(),
                poll: Instant::now(),
                fold,
                focus: false,
                dirty: None,
                failed: false,
            }))
        }),
    )
}
struct Mist {
    settings: settings::Settings,
    store: Option<Store>,
    b: Book,
    error: Option<String>,
    edit: Option<(usize, Entry)>,
    tags: Option<[String; 3]>,
    undo: Option<(String, Instant)>,
    motion: motion::Motion,
    tools: Tools,
    timeline: timeline::Timeline,
    poll: Instant,
    fold: bool,
    focus: bool,
    dirty: Option<Instant>,
    failed: bool,
}
fn drag(ui: &mut Ui, r: Rect) -> bool {
    let a = ui
        .interact(r, Id::new("drag"), Sense::click_and_drag())
        .on_hover_cursor(CursorIcon::Grab);
    if a.drag_started() {
        ui.ctx().send_viewport_cmd(ViewportCommand::StartDrag)
    }
    a.clicked()
}
fn short(ui: &Ui, x: f32, y: f32, w: f32, t: &str, c: Color32, done: bool) {
    let mut job = text::LayoutJob::simple_singleline(
        t.lines().next().unwrap_or("").into(),
        FontId::proportional(15.),
        c,
    );
    job.wrap.max_width = w;
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    let g = ui.fonts(|f| f.layout_job(job));
    if done {
        ui.painter().line_segment(
            [pos2(x, y), pos2(x + g.size().x, y)],
            Stroke::new(1., colors(ui).soft),
        );
    }
    ui.painter().galley(pos2(x, y - g.size().y / 2.), g, c);
}
impl Mist {
    fn toggle(&mut self, ctx: &Context) {
        self.dirty = Some(Instant::now());
        self.b.mini = !self.b.mini;
        let new_size = size(self.b.mini);
        if !self.b.mini {
            if let (Some(r), Some(m)) =
                ctx.input(|i| (i.viewport().outer_rect, i.viewport().monitor_size))
            {
                if r.min.x >= 0. && r.min.y >= 0. && r.min.x < m.x && r.min.y < m.y {
                    let pos = r
                        .min
                        .min((m - new_size - vec2(4., 44.)).max(Vec2::ZERO).to_pos2());
                    if pos != r.min {
                        ctx.send_viewport_cmd(ViewportCommand::OuterPosition(pos));
                    }
                }
            }
        }
        ctx.send_viewport_cmd(ViewportCommand::InnerSize(new_size));
        ctx.request_repaint();
    }
    fn mini(&mut self, ui: &mut Ui) {
        let pal = colors(ui);
        let v = self.b.visible();
        let tasks: Vec<_> = v
            .iter()
            .copied()
            .filter(|&i| !self.b.items[i].done && !self.b.items[i].memo)
            .collect();
        let expand = drag(ui, rect(42., 0., 205., 52.));
        if let Some(&i) = tasks.first() {
            let e = &mut self.b.items[i];
            short(ui, 46., 26., 158., &e.text, pal.ink, false);
            if check(ui, 24., 26., false) {
                self.dirty = Some(Instant::now());
                if !self.motion.reduced && std::env::var_os("MIST_REDUCE_MOTION").is_none() {
                    self.motion.capsule = Some(Instant::now());
                }
                e.complete()
            }
        } else {
            let text = v
                .iter()
                .map(|&i| &self.b.items[i])
                .find(|e| e.memo)
                .map(|e| e.text.as_str())
                .unwrap_or(if v.is_empty() {
                    "随手记一笔"
                } else {
                    "待办已全部完成"
                });
            short(ui, 46., 26., 158., text, pal.ink, false);
            if icon(ui, 24., 26., "note", "展开", pal.accent) {
                self.toggle(ui.ctx())
            }
        }
        if let Some(at) = self.motion.capsule {
            let t = at.elapsed().as_secs_f32() / 0.28;
            if t < 1. {
                let p = ui.painter();
                let o = pos2(24., 26.);
                p.circle_filled(o, 11., pal.paper);
                p.circle_stroke(
                    o,
                    10. + t * 9.,
                    Stroke::new(1.4, pal.accent.gamma_multiply((1. - t) * 0.55)),
                );
                p.circle_filled(
                    o,
                    10. + 1.3 * (t * std::f32::consts::PI).sin(),
                    pal.accent.gamma_multiply(((1. - t) * 2.).min(1.)),
                );
                p.add(Shape::line(
                    vec![o + vec2(-4., 0.), o + vec2(-1., 3.), o + vec2(4., -3.)],
                    Stroke::new(1.7, Color32::WHITE.gamma_multiply(1. - t)),
                ));
                p.rect_filled(
                    rect(44., 8., 162., 36.),
                    5,
                    pal.paper.gamma_multiply((1. - t).powi(3)),
                );
                ui.ctx().request_repaint();
            } else {
                self.motion.capsule = None;
            }
        }
        ui.painter().circle_filled(pos2(225., 26.), 12., pal.fill);
        ui.painter().text(
            pos2(225., 26.),
            Align2::CENTER_CENTER,
            tasks.len().to_string(),
            FontId::proportional(13.),
            pal.soft,
        );
        if icon(ui, 263., 26., "add", "快速记录", pal.accent) {
            self.toggle(ui.ctx());
            self.focus = true
        } else if expand {
            self.toggle(ui.ctx())
        }
    }
    fn header(&mut self, ui: &mut Ui, n: usize) {
        let pal = colors(ui);
        drag(ui, rect(0., 0., 152., 79.));
        if icon(ui, 170., 26., "settings", "设置  Ctrl / ⌘ ,", pal.soft) {
            self.settings.open = true;
            self.undo = None;
        }
        if icon(
            ui,
            207.,
            26.,
            "search",
            "搜索全部记录  Ctrl / ⌘ F",
            pal.soft,
        ) {
            self.browse(Scope::All)
        }
        let a = hit(ui, rect(273., 48., 88., 29.), "按日期查看已完成任务");
        if a.hovered() {
            ui.painter().rect_filled(a.rect, 10, pal.fill);
        }
        for (j, h) in [7., 14., 10.].into_iter().enumerate() {
            ui.painter()
                .rect_filled(rect(284. + j as f32 * 5., 69. - h, 3., h), 2, pal.accent);
        }
        label(ui, 305., 62., 13., pal.accent, "时间轴");
        if a.clicked() {
            self.timeline.open()
        }
        if icon(ui, 244., 26., "trash", "回收站", pal.soft) {
            self.browse(Scope::Trash)
        }

        title(ui, "备忘录");
        let d = Local::now();
        let day =
            ["一", "二", "三", "四", "五", "六", "日"][d.weekday().num_days_from_monday() as usize];
        label(
            ui,
            22.,
            63.,
            13.,
            pal.soft,
            format!("{}月{}日 星期{day}   ·   {n} 项待办", d.month(), d.day()),
        );
        if icon(
            ui,
            281.,
            26.,
            "pin",
            if self.b.pin {
                "取消窗口置顶"
            } else {
                "窗口置顶"
            },
            if self.b.pin { pal.accent } else { pal.soft },
        ) {
            self.dirty = Some(Instant::now());
            self.b.pin = !self.b.pin;
            ui.ctx()
                .send_viewport_cmd(ViewportCommand::WindowLevel(level(self.b.pin)))
        }
        if icon(ui, 318., 26., "mini", "收起为胶囊  Esc", pal.soft) {
            self.toggle(ui.ctx())
        }
        if icon(
            ui,
            354.,
            26.,
            "x",
            if self.settings.close_in_background() {
                "隐藏到后台"
            } else {
                "退出"
            },
            pal.soft,
        ) {
            ui.ctx().send_viewport_cmd(ViewportCommand::Close)
        }
        let t = &self.b.tags;
        if let Some(i) = segments(
            ui,
            rect(18., 87., 304., 34.),
            &["全部", &t[0], &t[1], &t[2]],
            self.b.filter,
            "filter",
        ) {
            self.dirty = Some(Instant::now());
            self.b.filter = i;
        }
        if icon(ui, 346., 104., "edit", "修改标签名称", pal.soft) {
            self.tags = Some(self.b.tags.clone())
        }
    }
    fn list(&mut self, ui: &mut Ui, v: &[usize]) {
        let pal = colors(ui);
        let rows = self.motion.rows(ui, &self.b, v);
        if rows.is_empty() {
            ui.painter().circle_filled(pos2(190., 246.), 26., pal.fill);
            if icon(ui, 190., 246., "add", "新增记录", pal.accent) {
                self.focus = true
            }
            for (y, t, s, c) in [
                (296., "暂无记录", 16., pal.ink),
                (324., "在下方输入内容，按回车添加", 13., pal.soft),
            ] {
                ui.painter().text(
                    pos2(190., y),
                    Align2::CENTER_CENTER,
                    t,
                    FontId::proportional(s),
                    c,
                );
            }
            return;
        }
        let completed = v.iter().filter(|&&i| self.b.items[i].done).count();
        let mut divider = false;
        let first_finish =
            completed > 0 && completed == rows.iter().filter(|r| r.finishing()).count();
        let area = rect(12., 130., 356., 298.);
        ui.scope_builder(UiBuilder::new().max_rect(area), |ui| {
            ui.spacing_mut().item_spacing = Vec2::ZERO;
            let mut scroll = ScrollArea::vertical().id_salt(self.b.filter);
            if std::mem::take(&mut self.motion.reveal) {
                scroll = scroll.vertical_scroll_offset(0.);
            }
            scroll.max_height(area.height()).show(ui, |ui| {
                for (slot, row) in rows.iter().enumerate() {
                    let i = row.index;
                    if row.paint_exit(ui, &self.b) {
                        continue;
                    }
                    let e = &mut self.b.items[i];
                    if e.done && !divider {
                        divider = true;
                        let (_, r) = ui.allocate_space(vec2(346., 34.));
                        let y = r.center().y;
                        if icon(
                            ui,
                            30.,
                            y,
                            if self.fold { "right" } else { "down" },
                            "切换已完成",
                            pal.soft,
                        ) {
                            self.fold = !self.fold
                        }
                        label(ui, 51., y, 13., pal.soft, format!("已完成  {completed}"));
                        if hit(ui, rect(46., y - 15., 140., 30.), "").clicked() {
                            self.fold = !self.fold
                        }
                    }
                    if e.done && self.fold {
                        break;
                    }
                    let progress = e
                        .progress
                        .last()
                        .filter(|_| !e.done)
                        .map(|p| format!("AI · {}", p.state()));
                    let full = if e.pending().is_some() || progress.is_some() {
                        65.
                    } else {
                        52.
                    };
                    let h = full * row.enter;
                    let (_, r) = ui.allocate_space(vec2(348., h));
                    if !ui.is_rect_visible(r) {
                        continue;
                    }
                    let clip = ui.clip_rect();
                    ui.set_clip_rect(clip.intersect(r));
                    let y = r.center().y + 8. * (1. - row.enter);
                    let a = hit(ui, rect(46., y - h / 2. + 2., 311., h - 4.), "编辑记录");
                    if a.hovered() {
                        ui.painter().rect_filled(r, 10, pal.fill);
                    }
                    if e.memo {
                        if icon(ui, 30., y, "note", "编辑随记", pal.soft) {
                            self.edit = Some((i, e.clone()))
                        }
                    } else if check(ui, 30., y, e.done) {
                        self.dirty = Some(Instant::now());
                        self.motion.start(
                            e,
                            slot,
                            self.b.filter,
                            if e.done { Kind::Enter } else { Kind::Finish },
                        );
                        ui.ctx().request_repaint();
                        e.complete()
                    }
                    let bottom = y + h / 2.;
                    let y = if let Some(t) = e.pending() {
                        label(
                            ui,
                            51.,
                            y + 12.,
                            12.5,
                            pal.accent,
                            format!("{} 提醒   {}", stamp(t), progress.unwrap_or_default()),
                        );
                        y - 10.
                    } else if let Some(state) = progress {
                        label(ui, 51., y + 12., 12.5, pal.accent, state);
                        y - 10.
                    } else {
                        y
                    };
                    let mut x = 51.;
                    if e.star {
                        label(ui, x, y, 15., pal.soft, "★");
                        x += 19.;
                    }
                    let end = if e.tag > 0 && self.b.filter == 0 {
                        let tag = &self.b.tags[e.tag - 1];
                        let tag_rect = ui.painter().text(
                            pos2(354., y),
                            Align2::RIGHT_CENTER,
                            tag,
                            FontId::proportional(12.5),
                            pal.soft,
                        );
                        tag_rect.left() - 12.
                    } else {
                        354.
                    };
                    short(
                        ui,
                        x,
                        y,
                        end - x,
                        &e.text,
                        if e.done { pal.soft } else { pal.ink },
                        e.done,
                    );
                    ui.painter().line_segment(
                        [pos2(51., bottom - 1.), pos2(353., bottom - 1.)],
                        Stroke::new(1., pal.line),
                    );
                    if row.enter < 1. {
                        ui.painter().rect_filled(
                            r,
                            10,
                            pal.accent.gamma_multiply(0.12 * (1. - row.enter)),
                        );
                        ui.painter()
                            .rect_filled(r, 10, pal.paper.gamma_multiply(1. - row.enter));
                    }
                    ui.set_clip_rect(clip);
                    if a.clicked() {
                        self.edit = Some((i, e.clone()));
                        if e.pending().is_some()
                            && a.interact_pointer_pos().is_some_and(|p| p.y > y + 10.)
                        {
                            self.tools.pick(e.remind_at)
                        }
                    }
                }
                if first_finish && !divider {
                    let (_, r) = ui.allocate_space(vec2(346., 34.));
                    let y = r.center().y;
                    label(ui, 26., y, 19., pal.soft, if self.fold { "›" } else { "⌄" });
                    label(ui, 51., y, 13., pal.soft, format!("已完成  {completed}"));
                    if hit(ui, r, "切换已完成").clicked() {
                        self.fold = !self.fold;
                    }
                }
            });
        });
    }
    fn composer(&mut self, ui: &mut Ui) {
        let pal = colors(ui);
        let p = ui.painter();
        let field = rect(16., 440., 348., 50.);
        p.rect_filled(field, 18, pal.fill);
        let active = !self.b.draft.trim().is_empty();
        p.circle_filled(
            pos2(337., 465.),
            15.,
            if active { pal.accent } else { pal.ring },
        );
        if icon(
            ui,
            39.,
            465.,
            if self.b.memo { "note" } else { "task" },
            "切换待办 / 随记",
            pal.accent,
        ) {
            self.dirty = Some(Instant::now());
            self.b.memo = !self.b.memo;
            self.focus = true
        }
        let a = ui.put(
            rect(61., 453., 250., 24.),
            TextEdit::singleline(&mut self.b.draft)
                .id(Id::new("draft"))
                .font(FontId::proportional(15.))
                .frame(false)
                .text_color(pal.ink)
                .hint_text(
                    RichText::new(if self.b.memo {
                        "写一条随记…"
                    } else {
                        "添加待办…"
                    })
                    .color(pal.soft),
                ),
        );
        if a.has_focus() {
            ui.painter().rect_stroke(
                field,
                18,
                Stroke::new(1.5, pal.accent.gamma_multiply(0.55)),
                StrokeKind::Inside,
            );
        }
        if a.changed() {
            self.dirty = Some(Instant::now())
        }
        if self.focus {
            a.request_focus();
            self.focus = false
        }
        if ui
            .add_enabled_ui(active, |ui| {
                icon(ui, 337., 465., "send", "添加  Enter", Color32::WHITE)
            })
            .inner
            && active
            || (a.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)))
        {
            self.dirty = Some(Instant::now());
            if active {
                self.b.add();
                self.motion
                    .start(&self.b.items[0], 0, self.b.filter, Kind::Enter);
                self.motion.reveal = true;
                ui.ctx().request_repaint();
            }
            self.focus = true
        }
    }
    fn editor(&mut self, ui: &mut Ui, esc: bool) {
        let pal = colors(ui);
        drag(ui, rect(0., 0., 320., 60.));
        if icon(ui, 350., 30., "x", "取消编辑", pal.soft) || esc {
            self.edit = None;
            self.tags = None;
            return;
        }
        let save = pill(ui, rect(263., 447., 96., 36.), "保存", true, pal.accent)
            || ui.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::Enter));
        if let Some(tags) = &mut self.tags {
            title(ui, "编辑标签");
            label(
                ui,
                22.,
                79.,
                14.,
                pal.soft,
                "每个标签最多四个字，修改后同步到已有记录。",
            );
            for (i, t) in tags.iter_mut().enumerate() {
                let y = 129. + i as f32 * 62.;
                ui.painter()
                    .rect_filled(rect(21., y - 8., 338., 46.), 13, pal.fill);
                label(ui, 35., y + 14., 14., pal.soft, format!("{}", i + 1));
                ui.put(
                    rect(56., y, 290., 31.),
                    TextEdit::singleline(t)
                        .text_color(pal.ink)
                        .frame(false)
                        .char_limit(4)
                        .font(FontId::proportional(16.)),
                );
            }
            let clean = tags.clone().map(|s| s.trim().to_owned());
            if clean
                .iter()
                .enumerate()
                .any(|(i, t)| t.is_empty() || t == "全部" || clean[..i].contains(t))
            {
                label(ui, 22., 340., 14., pal.red, "请使用不同的非空标签名")
            } else if save {
                self.dirty = Some(Instant::now());
                self.b.tags = clean;
                self.tags = None
            }
        } else if let Some((i, e)) = &mut self.edit {
            title(ui, "编辑记录");
            if let Some(p) = e.progress.last() {
                label(ui, 22., 86., 14., pal.accent, format!("AI · {}", p.state()));
            } else if let Some(j) = segments(
                ui,
                rect(22., 70., 162., 33.),
                &["待办", "随记"],
                e.memo as usize,
                "kind",
            ) {
                e.memo = j == 1 && e.progress.is_empty();
                if e.memo {
                    e.done = false;
                    e.completed_at = None
                }
            }
            if pill(
                ui,
                rect(271., 72., 88., 29.),
                if e.star { "已置顶" } else { "置顶" },
                e.star,
                pal.soft,
            ) {
                e.star = !e.star
            }
            ui.painter()
                .rect_filled(rect(20., 114., 340., 155.), 14, pal.fill);
            ui.scope_builder(
                UiBuilder::new().max_rect(rect(32., 126., 316., 131.)),
                |ui| {
                    ScrollArea::vertical().max_height(131.).show(ui, |ui| {
                        ui.add(
                            TextEdit::multiline(&mut e.text)
                                .text_color(pal.ink)
                                .frame(false)
                                .desired_rows(10)
                                .desired_width(308.)
                                .font(FontId::proportional(16.)),
                        );
                    });
                },
            );
            if !e.done {
                let col = if e.remind_at.is_some() {
                    pal.accent
                } else {
                    pal.soft
                };
                let r = rect(20., 280., 340., 45.);
                let a = hit(ui, r, "设置提醒");
                ui.painter()
                    .rect_filled(r, 12, if a.hovered() { pal.line } else { pal.fill });
                let o = pos2(42., 302.);
                ui.painter().circle_stroke(o, 7.5, Stroke::new(1.5, col));
                ui.painter().add(Shape::line(
                    vec![o - vec2(0., 5.), o, o + vec2(4., 2.)],
                    Stroke::new(1.5, col),
                ));
                label(ui, 60., 302., 14., pal.ink, "提醒");
                ui.painter().text(
                    pos2(322., 302.),
                    Align2::RIGHT_CENTER,
                    e.remind_at.map(stamp).unwrap_or_else(|| "未设置".into()),
                    FontId::proportional(14.),
                    col,
                );
                label(ui, 334., 301., 21., pal.soft, "›");
                if a.clicked() {
                    self.tools.pick(e.remind_at)
                }
            } else {
                label(
                    ui,
                    22.,
                    302.,
                    13.,
                    pal.soft,
                    "已完成，恢复待办后可设置提醒。",
                )
            }
            label(ui, 22., 351., 13., pal.soft, "标签");
            let t = &self.b.tags;
            if let Some(j) = segments(
                ui,
                rect(22., 371., 336., 34.),
                &["无标签", &t[0], &t[1], &t[2]],
                e.tag,
                "edit-tags",
            ) {
                e.tag = j
            }
            if pill(ui, rect(22., 447., 76., 36.), "删除", true, pal.red) {
                self.dirty = Some(Instant::now());
                if let Some(slot) = self.b.visible().iter().position(|k| k == i) {
                    self.motion
                        .start(&self.b.items[*i], slot, self.b.filter, Kind::Remove);
                }
                ui.ctx().request_repaint();
                self.b.items[*i].deleted_at = Some(Local::now().timestamp());
                self.undo = Some((self.b.items[*i].uid.clone(), Instant::now()));
                self.tools.scope = None;
                self.timeline.date = None;
                self.edit = None
            } else if save && !e.text.trim().is_empty() {
                e.text = e.text.trim().into();
                self.dirty = Some(Instant::now());
                self.b.items[*i] = e.clone();
                self.edit = None
            }
        }
    }
    fn flush(&mut self) {
        if self.dirty.is_some() {
            if let Some(s) = &mut self.store {
                self.failed = s.save(&self.b).is_err();
                if !self.failed {
                    self.dirty = None
                } else {
                    self.dirty = Some(Instant::now())
                }
            }
        }
    }
    fn paint(&mut self, ui: &mut Ui) {
        let pal = colors(ui);
        let ctx = ui.ctx().clone();
        ui.painter().rect_filled(
            Rect::from_min_size(Pos2::ZERO, size(self.b.mini)),
            if self.b.mini { 26 } else { 22 },
            pal.paper,
        );
        ui.painter().rect_stroke(
            Rect::from_min_size(Pos2::ZERO, size(self.b.mini)),
            if self.b.mini { 26 } else { 22 },
            Stroke::new(1., pal.line),
            StrokeKind::Inside,
        );
        let esc = ctx.input(|i| i.key_pressed(Key::Escape));
        if let Some(err) = &self.error {
            label(
                ui,
                20.,
                52.,
                16.,
                pal.ink,
                "打开失败，请检查文件或已运行的实例",
            );
            ui.put(rect(20., 86., 330., 200.), Label::new(err).wrap());
            if pill(ui, rect(20., 430., 78., 34.), "退出", true, pal.accent) {
                ctx.send_viewport_cmd(ViewportCommand::Close)
            }
        } else if self.alarm(ui) {
            return;
        } else if self.settings.open {
            self.settings_page(ui, esc)
        } else if self.tools.picking {
            self.picker(ui, esc)
        } else if self.edit.is_some() || self.tags.is_some() {
            self.editor(ui, esc)
        } else if self.timeline.date.is_some() {
            self.history(ui, esc)
        } else if self.tools.scope.is_some() {
            self.library(ui, esc)
        } else if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::Comma)) {
            self.menu(&ctx, 5);
        } else if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::F)) {
            if self.b.mini {
                self.toggle(&ctx)
            }
            self.browse(Scope::All);
            ctx.request_repaint();
        } else if esc {
            self.toggle(&ctx)
        } else if self.b.mini {
            self.mini(ui)
        } else {
            let v = self.b.visible();
            let n = v
                .iter()
                .filter(|&&i| {
                    let e = &self.b.items[i];
                    !e.done && !e.memo
                })
                .count();
            self.header(ui, n);
            self.list(ui, &v);
            self.composer(ui);
            if self
                .undo
                .as_ref()
                .is_some_and(|(_, at)| at.elapsed() >= Duration::from_secs(6))
            {
                self.undo = None;
            }
            if let Some((uid, _)) = &self.undo {
                ui.painter()
                    .rect_filled(rect(14., 9., 140., 42.), 15, pal.paper);
                label(ui, 21., 30., 13., pal.ink, "已移入回收站");
                if pill(ui, rect(104., 15., 51., 29.), "撤销", true, pal.accent) {
                    if let Some(e) = self.b.items.iter_mut().find(|e| &e.uid == uid) {
                        e.restore(Local::now().timestamp());
                        self.motion.start(e, 0, self.b.filter, Kind::Enter);
                        ui.ctx().request_repaint();
                    }
                    self.undo = None;
                    self.dirty = Some(Instant::now());
                }
            }
        }
        if self.failed {
            label(ui, 12., 8., 12., pal.red, "保存失败，正在重试")
        }
    }
}
impl eframe::App for Mist {
    fn clear_color(&self, _: &Visuals) -> [f32; 4] {
        [0.; 4]
    }
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        ctx.request_repaint_after(Duration::from_secs(1));
        if self.poll.elapsed() >= Duration::from_millis(800)
            && self.dirty.is_none()
            && self.edit.is_none()
            && self.tags.is_none()
            && self.tools.trash_detail.is_none()
            && !self.tools.alert
        {
            self.poll = Instant::now();
            if let Some(store) = &mut self.store {
                match store.refresh(&mut self.b) {
                    Ok(_) => self.failed = false,
                    Err(_) => self.failed = true,
                }
            }
        }
        self.menu(ctx, tray::take());
        if ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::W)) {
            ctx.send_viewport_cmd(ViewportCommand::Close);
        }
        if cfg!(target_os = "macos") && ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::Q))
        {
            self.menu(ctx, 6);
        }
        let before = self.dirty;
        CentralPanel::default()
            .frame(Frame::NONE)
            .show(ctx, |ui| self.paint(ui));
        if self.dirty != before {
            ctx.request_repaint()
        }
        if ctx.input(|i| i.viewport().close_requested()) {
            self.flush();
            if self.failed {
                self.settings.quitting = false;
                ctx.send_viewport_cmd(ViewportCommand::CancelClose)
            } else if self.settings.close_in_background() {
                ctx.send_viewport_cmd(ViewportCommand::CancelClose);
                tray::hide(self.b.next_alarm().map_or(0, |a| a.0));
            }
        }
        if let Some(t) = self.dirty {
            if t.elapsed() >= Duration::from_millis(220) {
                self.flush()
            }
            ctx.request_repaint_after(Duration::from_millis(if self.failed { 2000 } else { 230 }));
        } else {
            ctx.request_repaint_after(Duration::from_secs(60))
        }
    }
    fn on_exit(&mut self, _: Option<&eframe::glow::Context>) {
        if self.settings.tray {
            tray::remove();
        }
        self.flush()
    }
}
