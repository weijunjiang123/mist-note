use crate::model::{Book, Entry};
use chrono::{Local, NaiveDate, TimeZone};
use serde::{Deserialize, Serialize};
use std::fmt::Write;

#[derive(Clone, Copy, Serialize, Deserialize, PartialEq, Debug)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    InProgress,
    Blocked,
    Done,
}
impl Status {
    pub fn label(self) -> &'static str {
        match self {
            Self::InProgress => "进行中",
            Self::Blocked => "阻塞",
            Self::Done => "完成",
        }
    }
}
#[derive(Clone, Serialize, Deserialize, PartialEq, Debug)]
pub struct Event {
    pub at: i64,
    pub key: String,
    pub status: Status,
    pub summary: String,
    pub percent: Option<u8>,
    pub ai: bool,
    pub title: String,
}
impl Event {
    pub fn local(&self) -> Option<chrono::DateTime<Local>> {
        Local.timestamp_opt(self.at, 0).single()
    }
    pub fn day(&self) -> Option<NaiveDate> {
        self.local().map(|t| t.date_naive())
    }
    pub fn state(&self) -> String {
        match self.percent {
            Some(p) => format!("{} {p}%", self.status.label()),
            None => self.status.label().into(),
        }
    }
}
impl Entry {
    pub fn log(
        &mut self,
        key: String,
        status: Status,
        summary: String,
        percent: Option<u8>,
        now: i64,
    ) -> Result<(), String> {
        if self.memo {
            return Err("随记无法记录任务进度".into());
        }
        let done = status == Status::Done;
        if (done && percent.is_some_and(|p| p != 100)) || (!done && percent == Some(100)) {
            return Err("只有完成状态可使用 100%".into());
        }
        let percent = if done { Some(100) } else { percent };
        if let Some(event) = self.progress.iter().find(|e| e.key == key) {
            return if event.status == status && event.summary == summary && event.percent == percent
            {
                Ok(())
            } else {
                Err("此事件编号已用于另一条更新".into())
            };
        }
        self.apply_done(done, now);
        self.progress.push(Event {
            at: now,
            key,
            status,
            summary,
            percent,
            ai: true,
            title: self.text.lines().next().unwrap_or("").to_owned(),
        });
        Ok(())
    }
}
#[derive(Serialize)]
pub struct TaskDay<'a> {
    pub id: &'a str,
    pub title: &'a str,
    pub status: Status,
    pub percent: Option<u8>,
    pub updates: Vec<&'a Event>,
}
impl TaskDay<'_> {
    pub fn last(&self) -> &Event {
        self.updates.last().expect("task day always has events")
    }
}
#[derive(Serialize)]
pub struct Daily<'a> {
    pub date: String,
    pub total: usize,
    pub done: usize,
    pub in_progress: usize,
    pub blocked: usize,
    pub ai_updates: usize,
    pub tasks: Vec<TaskDay<'a>>,
}
impl Book {
    pub fn daily(&self, d: NaiveDate) -> Daily<'_> {
        let mut report = Daily {
            date: d.to_string(),
            total: 0,
            done: 0,
            in_progress: 0,
            blocked: 0,
            ai_updates: 0,
            tasks: vec![],
        };
        for e in self
            .items
            .iter()
            .filter(|e| e.deleted_at.is_none() && !e.progress.is_empty())
        {
            let updates: Vec<_> = e.progress.iter().filter(|p| p.day() == Some(d)).collect();
            let Some(&last) = updates.last() else {
                continue;
            };
            let ai = updates.iter().filter(|p| p.ai).count();
            if ai == 0 {
                continue;
            }
            report.ai_updates += ai;
            report.total += 1;
            match last.status {
                Status::Done => report.done += 1,
                Status::InProgress => report.in_progress += 1,
                Status::Blocked => report.blocked += 1,
            }
            report.tasks.push(TaskDay {
                id: &e.uid,
                title: &last.title,
                status: last.status,
                percent: last.percent,
                updates,
            });
        }
        report.tasks.sort_by_key(|t| std::cmp::Reverse(t.last().at));
        report
    }
}
impl Daily<'_> {
    pub fn summary(&self) -> String {
        let mut out = format!(
            "{} · AI 工作日报\n参与 {} 项，完成 {}，进行中 {}，阻塞 {}，AI 更新 {} 次",
            self.date, self.total, self.done, self.in_progress, self.blocked, self.ai_updates
        );
        for status in [Status::Done, Status::InProgress, Status::Blocked] {
            for t in self.tasks.iter().filter(|t| t.status == status) {
                let _ = write!(out, "\n\n[{}] {}", t.last().state(), t.title);
                for event in &t.updates {
                    if let Some(time) = event.local() {
                        let _ = write!(
                            out,
                            "\n- {} {} · {}",
                            time.format("%H:%M"),
                            if event.ai { "AI" } else { "手动" },
                            event.summary
                        );
                    }
                }
            }
        }
        out
    }
}
