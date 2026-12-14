use super::*;
use mist_note::preferences::{Appearance, Permission, Preferences};
#[derive(Default)]
pub struct Settings {
    pub prefs: Preferences,
    pub open: bool,
    pub tray: bool,
    pub quitting: bool,
    tab: usize,
    copied: Option<Instant>,
    pub failed: bool,
}
impl Settings {
    pub fn close_in_background(&self) -> bool {
        self.tray && !self.quitting && !self.prefs.quit_on_close
    }
    pub fn theme(&self, ctx: &Context) {
        ctx.set_theme(match self.prefs.theme {
            Appearance::Light => ThemePreference::Light,
            Appearance::Dark => ThemePreference::Dark,
            Appearance::System => ThemePreference::System,
        });
    }
    pub fn new(cc: &eframe::CreationContext<'_>, store: Option<&Store>) -> Self {
        let prefs = store.map(Store::preferences).transpose();
        let s = Self {
            tray: store.is_some() && tray::install(cc),
            failed: prefs.is_err(),
            prefs: prefs.ok().flatten().unwrap_or_default(),
            ..Default::default()
        };
        if !matches!(
            std::env::args().nth(1).as_deref(),
            Some("--light" | "--dark")
        ) {
            s.theme(&cc.egui_ctx);
        }
        s
    }
}
fn switch(ui: &mut Ui, y: f32, name: &str, value: &mut bool) {
    let c = colors(ui);
    label(ui, 32., y, 15., c.ink, name);
    let a = hit(ui, rect(23., y - 21., 333., 42.), "");
    if a.clicked() {
        *value = !*value;
    }
    let t = ui.ctx().animate_bool_with_time(Id::new(name), *value, 0.14);
    let p = ui.painter();
    p.rect_filled(
        rect(303., y - 12., 42., 24.),
        12,
        if *value { c.accent } else { c.ring },
    );
    p.circle_filled(
        pos2(315. + 18. * t, y + 1.),
        10.,
        Color32::from_black_alpha(25),
    );
    p.circle_filled(pos2(315. + 18. * t, y), 10., Color32::WHITE);
}
impl Mist {
    pub fn menu(&mut self, ctx: &Context, cmd: i32) {
        if cmd == 0 {
            return;
        }
        if cmd == 6 {
            self.settings.quitting = true;
            ctx.send_viewport_cmd(ViewportCommand::Close);
            return;
        }
        ctx.send_viewport_cmd(ViewportCommand::Focus);
        if self.tools.alert || self.edit.is_some() || self.tags.is_some() || self.tools.picking {
            return;
        }
        self.settings.open = cmd == 5;
        self.timeline.date = None;
        self.tools.scope = None;
        self.tools.trash_detail = None;
        if self.b.mini != (cmd == 3) {
            self.toggle(ctx);
        }
        match cmd {
            2 => {
                self.b.memo = false;
                self.focus = true;
                self.dirty = Some(Instant::now());
            }
            4 => self.timeline.open(),
            _ => {}
        }
    }
    pub fn settings_page(&mut self, ui: &mut Ui, esc: bool) {
        let c = colors(ui);
        let s = &mut self.settings;
        drag(ui, rect(0., 0., 310., 58.));
        title(ui, "设置");
        if esc || icon(ui, 348., 31., "x", "返回清单  Esc", c.soft) {
            s.open = false;
            return;
        }
        if let Some(tab) = segments(
            ui,
            rect(18., 68., 344., 34.),
            &["外观", "功能", "MCP"],
            s.tab,
            "settings-tabs",
        ) {
            s.tab = tab;
            s.copied = None;
        }
        let old = s.prefs;
        let mut prefs = old;
        match s.tab {
            0 => {
                label(ui, 22., 136., 14., c.soft, "主题");
                if let Some(i) = segments(
                    ui,
                    rect(18., 156., 344., 35.),
                    &["跟随系统", "浅色", "深色"],
                    prefs.theme as usize,
                    "themes",
                ) {
                    prefs.theme = [Appearance::System, Appearance::Light, Appearance::Dark][i];
                }
                ui.painter()
                    .rect_filled(rect(18., 214., 344., 90.), 16, c.fill);
                switch(ui, 242., "减少动态效果", &mut prefs.reduced);
                label(ui, 32., 280., 13., c.soft, "关闭任务的滑入、淡出和勾选动效");
                ui.painter()
                    .rect_filled(rect(18., 324., 344., 92.), 16, c.fill);
                label(ui, 32., 350., 13., c.soft, "清单预览");
                ui.painter()
                    .circle_stroke(pos2(42., 386.), 9., Stroke::new(1.6, c.accent));
                label(ui, 63., 386., 15., c.ink, "整理今天的工作记录");
            }
            1 => {
                ui.painter()
                    .rect_filled(rect(18., 123., 344., 102.), 16, c.fill);
                let pin = self.b.pin;
                switch(ui, 149., "窗口置顶", &mut self.b.pin);
                if pin != self.b.pin {
                    self.dirty = Some(Instant::now());
                    ui.ctx()
                        .send_viewport_cmd(ViewportCommand::WindowLevel(level(self.b.pin)));
                }
                switch(ui, 198., "启动时展开已完成", &mut prefs.expand_completed);
                label(ui, 22., 256., 14., c.soft, "关闭主窗口时");
                if s.tray {
                    if let Some(i) = segments(
                        ui,
                        rect(18., 276., 344., 34.),
                        &["保留在后台", "退出雾笺"],
                        prefs.quit_on_close as usize,
                        "behavior",
                    ) {
                        prefs.quit_on_close = i == 1
                    }
                    label(
                        ui,
                        22.,
                        338.,
                        13.,
                        c.soft,
                        if prefs.quit_on_close {
                            "退出后将停止提醒"
                        } else if cfg!(windows) {
                            "右击系统托盘图标可打开菜单，提醒继续生效"
                        } else {
                            "右击菜单栏或程序坞图标，提醒继续生效"
                        },
                    );
                } else {
                    label(
                        ui,
                        22.,
                        290.,
                        13.,
                        c.soft,
                        "当前无系统托盘入口，关闭窗口将退出应用",
                    );
                }
                if pill(ui, rect(18., 378., 344., 36.), "退出雾笺", false, c.red) {
                    s.quitting = true;
                    ui.ctx().send_viewport_cmd(ViewportCommand::Close);
                }
            }
            _ => {
                label(ui, 22., 135., 14., c.soft, "本机访问权限");
                if let Some(i) = segments(
                    ui,
                    rect(18., 155., 344., 35.),
                    &["关闭", "只读", "允许读写"],
                    prefs.mcp as usize,
                    "policy",
                ) {
                    prefs.mcp = [Permission::Off, Permission::Read, Permission::Write][i];
                    s.copied = None;
                }
                label(
                    ui,
                    22.,
                    216.,
                    13.,
                    c.soft,
                    match prefs.mcp {
                        Permission::Off => "拒绝 MCP 客户端读取或更改记录",
                        Permission::Read => "可查询已保存的记录、标签及 AI 日报",
                        Permission::Write => "受信任的客户端可新建任务、更新进度及标签",
                    },
                );
                if prefs.mcp != Permission::Off {
                    ui.painter()
                        .rect_filled(rect(18., 244., 344., 170.), 16, c.fill);
                    label(ui, 32., 271., 15., c.ink, "客户端配置");
                    label(
                        ui,
                        32.,
                        301.,
                        13.,
                        c.soft,
                        "本地 stdio  ·  JSON  ·  包含当前程序路径",
                    );
                    label(
                        ui,
                        32.,
                        325.,
                        13.,
                        c.soft,
                        "粘贴到客户端的 MCP 设置，保存后重新连接",
                    );
                    let copied = s
                        .copied
                        .is_some_and(|at| at.elapsed() < Duration::from_secs(2));
                    if pill(
                        ui,
                        rect(32., 355., 316., 37.),
                        if copied {
                            "已复制"
                        } else {
                            "复制 MCP 配置"
                        },
                        true,
                        c.accent,
                    ) {
                        if let Some(config) = std::env::current_exe()
                            .ok()
                            .and_then(|exe| old.config(&exe))
                        {
                            ui.ctx().copy_text(config);
                            s.copied = Some(Instant::now());
                        } else {
                            s.failed = true
                        }
                    }
                }
            }
        }
        if old != prefs {
            if self
                .store
                .as_ref()
                .is_some_and(|db| db.configure(&prefs).is_ok())
            {
                s.failed = false;
                s.prefs = prefs;
                if old.theme != prefs.theme {
                    s.theme(ui.ctx());
                }
                if old.expand_completed != prefs.expand_completed {
                    self.fold = !prefs.expand_completed;
                }
                self.motion.reduced = prefs.reduced;
            } else {
                s.failed = true
            }
        }
        if s.failed {
            label(ui, 22., 462., 13., c.red, "设置操作失败，请重试");
        } else {
            label(
                ui,
                22.,
                462.,
                13.,
                c.soft,
                concat!("雾笺   ·   ", env!("CARGO_PKG_VERSION")),
            );
            label(ui, 284., 462., 13., c.soft, "自动保存");
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_hide_when_an_exit_route_exists() {
        let mut s = Settings::default();
        assert!(!s.close_in_background());
        s.tray = true;
        assert!(s.close_in_background());
        s.prefs.quit_on_close = true;
        assert!(!s.close_in_background());
        s.prefs.quit_on_close = false;
        s.quitting = true;
        assert!(!s.close_in_background());
    }
}
