use crate::preferences::{Permission, Preferences};
use crate::progress::{Event, Status};
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, File},
    io,
    path::PathBuf,
};
#[derive(Clone, Serialize, Deserialize, PartialEq, Debug)]
pub struct Entry {
    #[serde(default)]
    pub progress: Vec<Event>,
    #[serde(default = "new_id")]
    pub uid: String,
    #[serde(default)]
    pub completed_at: Option<i64>,
    pub text: String,
    pub tag: usize,
    pub memo: bool,
    pub done: bool,
    pub star: bool,
    #[serde(default)]
    pub deleted_at: Option<i64>,
    #[serde(default)]
    pub remind_at: Option<i64>,
}
#[derive(Clone, Serialize, Deserialize, PartialEq, Debug)]
pub struct Book {
    pub items: Vec<Entry>,
    pub tags: [String; 3],
    pub filter: usize,
    pub pin: bool,
    pub mini: bool,
    pub draft: String,
    pub memo: bool,
}
impl Default for Book {
    fn default() -> Self {
        Self {
            items: vec![],
            tags: ["工作".into(), "生活".into(), "灵感".into()],
            filter: 0,
            pin: true,
            mini: false,
            draft: String::new(),
            memo: false,
        }
    }
}
impl Book {
    pub fn visible(&self) -> Vec<usize> {
        let mut v: Vec<_> = (0..self.items.len())
            .filter(|&i| {
                self.items[i].deleted_at.is_none()
                    && (self.filter == 0 || self.items[i].tag == self.filter)
            })
            .collect();
        v.sort_by_key(|&i| {
            let x = &self.items[i];
            (x.done, !x.star)
        });
        v
    }
    pub fn add(&mut self) {
        if self.draft.trim().is_empty() {
            return;
        }
        self.items.insert(
            0,
            Entry {
                text: self.draft.trim().into(),
                memo: self.memo,
                tag: self.filter,
                ..Default::default()
            },
        );
        self.draft.clear()
    }
}
impl Entry {
    pub fn pending(&self) -> Option<i64> {
        if self.done || self.deleted_at.is_some() {
            None
        } else {
            self.remind_at
        }
    }
    pub fn complete(&mut self) {
        self.set_done(!self.done, chrono::Local::now().timestamp());
    }
    pub fn restore(&mut self, now: i64) {
        self.deleted_at = None;
        if self.remind_at.is_some_and(|at| at <= now) {
            self.remind_at = None;
        }
    }
}
#[derive(Default, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Scope {
    #[default]
    All,
    Scheduled,
    Trash,
}
impl Book {
    pub fn next_alarm(&self) -> Option<(i64, usize)> {
        self.items
            .iter()
            .enumerate()
            .filter_map(|(i, e)| e.pending().map(|t| (t, i)))
            .min()
    }
    // Search the already loaded, unsaved state too. Literal matching handles
    // Chinese single characters and punctuation without a tokenizer.
    pub fn search(&self, scope: Scope, query: &str) -> Vec<usize> {
        let lower = query.to_lowercase();
        let terms: Vec<_> = lower.split_whitespace().collect();
        let mut matches: Vec<_> = self
            .items
            .iter()
            .enumerate()
            .filter_map(|(i, e)| {
                if (scope == Scope::Trash) != e.deleted_at.is_some()
                    || (scope == Scope::Scheduled && e.pending().is_none())
                {
                    return None;
                }
                if !terms.is_empty() {
                    let body = e.text.to_lowercase();
                    let tag = if e.tag > 0 {
                        self.tags[e.tag - 1].to_lowercase()
                    } else {
                        String::new()
                    };
                    if !terms.iter().all(|t| body.contains(t) || tag.contains(t)) {
                        return None;
                    }
                }
                Some(i)
            })
            .collect();
        match scope {
            Scope::Trash => matches.sort_by_key(|&i| std::cmp::Reverse(self.items[i].deleted_at)),
            Scope::Scheduled => matches.sort_by_key(|&i| self.items[i].remind_at),
            Scope::All => matches.sort_by_key(|&i| (self.items[i].done, !self.items[i].star)),
        }
        matches
    }
}
use rusqlite::{params, Connection, Transaction};

pub fn new_id() -> String {
    let mut bytes = [0u8; 16];
    getrandom::fill(&mut bytes).expect("OS randomness unavailable");
    format!("{:032x}", u128::from_be_bytes(bytes))
}
impl Default for Entry {
    fn default() -> Self {
        Self {
            uid: new_id(),
            progress: vec![],
            text: String::new(),
            tag: 0,
            memo: false,
            star: false,
            done: false,
            deleted_at: None,
            remind_at: None,
            completed_at: None,
        }
    }
}
impl Entry {
    pub fn set_done(&mut self, done: bool, now: i64) {
        if done != self.done && !self.progress.is_empty() {
            self.progress.push(Event {
                at: now,
                key: new_id(),
                status: if done {
                    Status::Done
                } else {
                    Status::InProgress
                },
                summary: if done { "手动完成" } else { "重新打开" }.into(),
                percent: done.then_some(100),
                ai: false,
                title: self.text.lines().next().unwrap_or("").into(),
            });
        }
        self.apply_done(done, now)
    }
    pub(crate) fn apply_done(&mut self, done: bool, now: i64) {
        if self.done != done {
            self.done = done;
            self.completed_at = done.then_some(now);
            self.remind_at = None;
        }
    }
    pub fn completed(&self) -> bool {
        self.deleted_at.is_none() && self.done && !self.memo
    }
    pub fn finished(&self) -> Option<chrono::DateTime<chrono::Local>> {
        use chrono::TimeZone;
        chrono::Local.timestamp_opt(self.completed_at?, 0).single()
    }
}
impl Book {
    pub fn day(&self, date: Option<chrono::NaiveDate>) -> Vec<usize> {
        let mut ids: Vec<_> = self
            .items
            .iter()
            .enumerate()
            .filter(|(_, e)| e.completed() && e.finished().map(|d| d.date_naive()) == date)
            .map(|(i, _)| i)
            .collect();
        ids.sort_by_key(|&i| self.items[i].completed_at);
        ids
    }
}

// MCP may prepend new notes or patch existing ones, never purge them.
// Replay local edits by immutable ID over the newest committed snapshot.
fn merge(base: &Book, local: &Book, mut remote: Book) -> Book {
    use std::collections::HashMap;
    let index = |b: &Book| {
        b.items
            .iter()
            .enumerate()
            .map(|(i, e)| (e.uid.clone(), i))
            .collect::<HashMap<_, _>>()
    };
    let old = index(base);
    let latest = index(&remote);
    let mut added = Vec::new();
    for edit in &local.items {
        let Some(&i) = old.get(&edit.uid) else {
            added.push(edit.clone());
            continue;
        };
        let orig = &base.items[i];
        if edit == orig {
            continue;
        }
        let Some(&j) = latest.get(&edit.uid) else {
            continue;
        };
        let e = &mut remote.items[j];
        if edit.text != orig.text {
            if e.text != orig.text && e.text != edit.text {
                let mut copy = edit.clone();
                copy.uid = new_id();
                copy.progress.clear();
                added.push(copy);
                continue;
            }
            e.text.clone_from(&edit.text);
        }
        if edit.tag != orig.tag {
            e.tag = edit.tag
        }
        if edit.star != orig.star {
            e.star = edit.star
        }
        if edit.deleted_at != orig.deleted_at {
            e.deleted_at = edit.deleted_at
        }
        if edit.memo != orig.memo {
            e.memo = edit.memo
        }
        if edit.progress.len() > orig.progress.len() {
            e.progress
                .extend_from_slice(&edit.progress[orig.progress.len()..]);
        }
        if edit.done != orig.done || e.memo {
            e.done = edit.done && !e.memo;
            e.completed_at = edit.completed_at.filter(|_| e.done);
        }
        if edit.remind_at != orig.remind_at {
            e.remind_at = edit.remind_at
        }
        if e.done {
            e.remind_at = None;
        }
    }
    let kept = index(local);
    remote
        .items
        .retain(|e| !old.contains_key(&e.uid) || kept.contains_key(&e.uid));
    added.append(&mut remote.items);
    let mut result = local.clone();
    result.items = added;
    for i in 0..3 {
        if base.tags[i] == local.tags[i] {
            result.tags[i].clone_from(&remote.tags[i]);
        }
    }
    if !valid_tags(&result.tags) {
        result.tags.clone_from(&local.tags);
    }
    result
}
pub fn valid_tags(tags: &[String; 3]) -> bool {
    tags.iter().enumerate().all(|(i, t)| {
        !t.trim().is_empty()
            && t != "全部"
            && t.chars().count() <= 4
            && !t.chars().any(char::is_control)
            && !tags[..i].contains(t)
    })
}
fn version(db: &Connection) -> io::Result<i64> {
    db.query_row("PRAGMA data_version", [], |r| r.get(0))
        .map_err(db_error)
}

pub struct Store {
    revision: i64,
    db: Connection,
    saved: Book,
    _lock: File,
}
fn db_error(err: rusqlite::Error) -> io::Error {
    io::Error::other(err)
}
fn invalid() -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        "数据不完整或版本不兼容，已停止加载",
    )
}

fn load(db: &Connection) -> io::Result<Book> {
    let mut b = db
        .query_row(
            "SELECT selected,pin,mini,draft,memo FROM settings WHERE id=1",
            [],
            |r| {
                Ok(Book {
                    filter: r.get(0)?,
                    pin: r.get(1)?,
                    mini: r.get(2)?,
                    draft: r.get(3)?,
                    memo: r.get(4)?,
                    ..Default::default()
                })
            },
        )
        .map_err(db_error)?;
    for (i, t) in b.tags.iter_mut().enumerate() {
        *t = db
            .query_row("SELECT name FROM tags WHERE id=?", [i + 1], |r| r.get(0))
            .map_err(db_error)?;
    }
    let mut q = db
        .prepare("SELECT slot,body,coalesce(tag_id,0),memo,done,star,deleted_at,remind_at,uid,completed_at,progress FROM notes ORDER BY slot")
        .map_err(db_error)?;
    let rows = q
        .query_map([], |r| {
            Ok((
                r.get::<_, usize>(0)?,
                Entry {
                    text: r.get(1)?,
                    tag: r.get(2)?,
                    memo: r.get(3)?,
                    done: r.get(4)?,
                    star: r.get(5)?,
                    deleted_at: r.get(6)?,
                    remind_at: r.get(7)?,
                    uid: r.get(8)?,
                    completed_at: r.get(9)?,
                    progress: serde_json::from_str(&r.get::<_, String>(10)?).map_err(|e| {
                        rusqlite::Error::FromSqlConversionFailure(
                            10,
                            rusqlite::types::Type::Text,
                            Box::new(e),
                        )
                    })?,
                },
            ))
        })
        .map_err(db_error)?;
    for row in rows {
        let (slot, e) = row.map_err(db_error)?;
        if slot != b.items.len() || e.tag > 3 {
            return Err(invalid());
        }
        b.items.push(e);
    }
    b.items.reverse();
    if b.filter > 3 {
        return Err(invalid());
    }
    Ok(b)
}

// Slots start at the oldest record, so prepending a note adds just one row.
fn write_changes(tx: &Transaction<'_>, old: Option<&Book>, b: &Book) -> rusqlite::Result<()> {
    for (i, name) in b.tags.iter().enumerate() {
        if old.is_none_or(|o| o.tags[i] != *name) {
            tx.execute("INSERT INTO tags(id,name) VALUES(?,?) ON CONFLICT(id) DO UPDATE SET name=excluded.name",params![i+1,name])?;
        }
    }
    if old.is_none_or(|o| {
        o.filter != b.filter
            || o.pin != b.pin
            || o.mini != b.mini
            || o.draft != b.draft
            || o.memo != b.memo
    }) {
        tx.execute(
            "INSERT OR REPLACE INTO settings(id,selected,pin,mini,draft,memo) VALUES(1,?,?,?,?,?)",
            params![b.filter, b.pin, b.mini, b.draft, b.memo],
        )?;
    }
    let prev = old.map_or(&[][..], |o| o.items.as_slice());
    if prev.len() > b.items.len() {
        tx.execute("DELETE FROM notes WHERE slot>=?", [b.items.len()])?;
    }
    let mut stmt = tx.prepare_cached(
        "INSERT OR REPLACE INTO notes(slot,body,tag_id,memo,done,star,deleted_at,remind_at,uid,completed_at,progress) VALUES(?,?,?,?,?,?,?,?,?,?,?)",
    )?;
    for (slot, e) in b.items.iter().rev().enumerate() {
        if slot < prev.len() && prev[prev.len() - 1 - slot] == *e {
            continue;
        }
        stmt.execute(params![
            slot,
            e.text,
            (e.tag != 0).then_some(e.tag),
            e.memo,
            e.done,
            e.star,
            e.deleted_at,
            e.remind_at,
            e.uid,
            e.completed_at,
            serde_json::to_string(&e.progress)
                .map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))?
        ])?;
    }
    Ok(())
}

impl Store {
    pub fn open(dir: PathBuf) -> io::Result<(Self, Book)> {
        fs::create_dir_all(&dir)?;
        let lock = File::options()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(dir.join("mist.lock"))?;
        fs2::FileExt::try_lock_exclusive(&lock)?;
        let mut db = Connection::open(dir.join("notes.sqlite3")).map_err(db_error)?;
        db.execute_batch("PRAGMA foreign_keys=ON; PRAGMA synchronous=FULL;")
            .map_err(db_error)?;
        let version: i64 = db
            .query_row("PRAGMA user_version", [], |r| r.get(0))
            .map_err(db_error)?;
        match version {
            0 => {
                let existing: i64 = db
                    .query_row("SELECT count(*) FROM sqlite_master", [], |r| r.get(0))
                    .map_err(db_error)?;
                if existing != 0 {
                    return Err(invalid());
                }
                let legacy: Book = match fs::read(dir.join("notes.json")) {
                    Ok(bytes) => serde_json::from_slice(&bytes)?,
                    Err(e) if e.kind() == io::ErrorKind::NotFound => Book::default(),
                    Err(e) => return Err(e),
                };
                if legacy.filter > 3 || legacy.items.iter().any(|e| e.tag > 3) {
                    return Err(invalid());
                }
                let tx = db.transaction().map_err(db_error)?;
                tx.execute_batch(include_str!("schema.sql"))
                    .map_err(db_error)?;
                tx.execute_batch(include_str!("migration_2.sql"))
                    .map_err(db_error)?;
                tx.execute_batch(include_str!("migration_3.sql"))
                    .map_err(db_error)?;
                tx.execute_batch(include_str!("migration_4.sql"))
                    .map_err(db_error)?;
                write_changes(&tx, None, &legacy).map_err(db_error)?;
                if load(&tx)? != legacy {
                    return Err(invalid());
                }
                tx.commit().map_err(db_error)?;
            }
            1..=3 => {
                let tx = db.transaction().map_err(db_error)?;
                if version == 1 {
                    tx.execute_batch(include_str!("migration_2.sql"))
                        .map_err(db_error)?;
                }
                if version <= 2 {
                    tx.execute_batch(include_str!("migration_3.sql"))
                        .map_err(db_error)?;
                }
                tx.execute_batch(include_str!("migration_4.sql"))
                    .map_err(db_error)?;
                load(&tx)?;
                tx.commit().map_err(db_error)?;
            }
            4 => {}
            _ => return Err(invalid()),
        }
        // Preserve explicit --allow-write configurations on upgrades.
        let prefs = Preferences {
            mcp: if version == 0 {
                Permission::Read
            } else {
                Permission::Write
            },
            ..Default::default()
        };
        db.execute_batch("CREATE TABLE IF NOT EXISTS preferences(id INTEGER PRIMARY KEY CHECK(id=1), value TEXT NOT NULL)").map_err(db_error)?;
        db.execute(
            "INSERT OR IGNORE INTO preferences VALUES (1,?1)",
            [serde_json::to_string(&prefs)?],
        )
        .map_err(db_error)?;
        let revision = self::version(&db)?;
        let tx = db.transaction().map_err(db_error)?;
        let b = load(&tx)?;
        tx.commit().map_err(db_error)?;
        Ok((
            Self {
                revision,
                db,
                saved: b.clone(),
                _lock: lock,
            },
            b,
        ))
    }
    pub fn preferences(&self) -> io::Result<Preferences> {
        Preferences::load(&self.db).map_err(db_error)
    }
    pub fn configure(&self, p: &Preferences) -> io::Result<()> {
        self.db
            .execute(
                "INSERT OR REPLACE INTO preferences VALUES (1,?1)",
                [serde_json::to_string(p)?],
            )
            .map_err(db_error)?;
        Ok(())
    }
    pub fn save(&mut self, b: &Book) -> io::Result<()> {
        if self.saved == *b {
            return Ok(());
        }
        let tx = self
            .db
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
            .map_err(db_error)?;
        if version(&tx)? != self.revision {
            let latest = load(&tx)?;
            let merged = merge(&self.saved, b, latest.clone());
            write_changes(&tx, Some(&latest), &merged).map_err(db_error)?;
        } else {
            write_changes(&tx, Some(&self.saved), b).map_err(db_error)?;
        }
        tx.commit().map_err(db_error)?;
        self.saved.clone_from(b);
        Ok(())
    }
    pub fn refresh(&mut self, b: &mut Book) -> io::Result<bool> {
        let revision = version(&self.db)?;
        if revision == self.revision {
            return Ok(false);
        }
        let tx = self.db.transaction().map_err(db_error)?;
        let fresh = load(&tx)?;
        tx.commit().map_err(db_error)?;
        self.saved.clone_from(&fresh);
        *b = fresh;
        self.revision = revision;
        Ok(true)
    }
}
pub fn access<T>(
    dir: &std::path::Path,
    write: bool,
    f: impl FnOnce(&mut Book) -> Result<T, String>,
) -> Result<T, String> {
    use rusqlite::{OpenFlags, TransactionBehavior};
    let flags = if write {
        OpenFlags::SQLITE_OPEN_READ_WRITE
    } else {
        OpenFlags::SQLITE_OPEN_READ_ONLY
    };
    let mut db = Connection::open_with_flags(dir.join("notes.sqlite3"), flags)
        .map_err(|_| "请先启动 Mist 0.6 完成数据库初始化")?;
    db.execute_batch("PRAGMA foreign_keys=ON")
        .map_err(|e| e.to_string())?;
    let tx = db
        .transaction_with_behavior(if write {
            TransactionBehavior::Immediate
        } else {
            TransactionBehavior::Deferred
        })
        .map_err(|e| e.to_string())?;
    if tx
        .query_row("PRAGMA user_version", [], |r| r.get::<_, i64>(0))
        .map_err(|e| e.to_string())?
        != 4
    {
        return Err("请先启动 Mist 0.6 升级数据库".into());
    }
    let policy = Preferences::load(&tx)
        .map_err(|_| "请启动新版雾笺初始化设置")?
        .mcp;
    if policy == Permission::Off || (write && policy != Permission::Write) {
        return Err("MCP 权限不足".into());
    }
    let mut book = load(&tx).map_err(|e| e.to_string())?;
    let old = write.then(|| book.clone());
    let output = f(&mut book)?;
    if let Some(prev) = old {
        write_changes(&tx, Some(&prev), &book).map_err(|e| e.to_string())?;
    }
    tx.commit().map_err(|e| e.to_string())?;
    Ok(output)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn order_and_filter() {
        let mut b = Book::default();
        for (tag, text) in [(1, "a"), (2, "b"), (1, "c"), (1, " ")] {
            b.filter = tag;
            b.draft = text.into();
            b.add()
        }
        b.items[2].star = true;
        assert_eq!(b.visible(), [2, 0]);
        b.items[2].done = true;
        assert_eq!(b.visible(), [0, 2]);
        b.filter = 0;
        assert_eq!(b.visible(), [0, 1, 2])
    }
    #[test]
    fn disk() {
        let d = tempfile::tempdir().unwrap();
        let open = || Store::open(d.path().into());
        let (mut s, mut b) = open().unwrap();
        assert!(open().is_err());
        s.save(&b).unwrap();
        b.draft = "中文\n随记".into();
        b.memo = true;
        b.add();
        s.save(&b).unwrap();
        drop(s);
        assert_eq!(open().unwrap().1, b);
    }
    #[test]
    fn import_once() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("notes.json");
        let open = || Store::open(d.path().into());
        fs::write(&p, "bad").unwrap();
        assert!(open().is_err());
        let mut b = Book::default();
        for t in 0..4 {
            b.filter = t;
            b.draft = format!("中文 🌿\n{t}");
            b.add()
        }
        b.items[1].star = true;
        b.items[2].done = true;
        b.items[3].memo = true;
        b.pin = false;
        b.mini = true;
        b.draft = "草稿".into();
        b.tags[0] = "自定义".into();
        let json = serde_json::to_vec(&b).unwrap();
        fs::write(&p, &json).unwrap();
        let (mut s, mut actual) = open().unwrap();
        assert_eq!(actual, b);
        assert_eq!(fs::read(&p).unwrap(), json);
        actual.items.remove(1);
        actual.tags[2] = "测试".into();
        s.save(&actual).unwrap();
        drop(s);
        assert_eq!(open().unwrap().1, actual);
        actual.items.clear();
        open().unwrap().0.save(&actual).unwrap();
        assert_eq!(open().unwrap().1, actual);
    }
    #[test]
    fn failed_transaction_preserves_previous_book() {
        let d = tempfile::tempdir().unwrap();
        let (mut s, mut b) = Store::open(d.path().into()).unwrap();
        b.items.push(Entry {
            tag: 9,
            ..Default::default()
        });
        b.draft = "rollback".into();
        b.tags[0] = "x".into();
        assert!(s.save(&b).is_err());
        assert_eq!(load(&s.db).unwrap(), Book::default());
        b.items[0].tag = 1;
        s.save(&b).unwrap();
        assert_eq!(load(&s.db).unwrap(), b);
    }
}

#[cfg(test)]
mod v4_tests {
    use super::*;
    #[test]
    fn upgrade_v1_and_persist_trash() {
        let d = tempfile::tempdir().unwrap();
        let db = Connection::open(d.path().join("notes.sqlite3")).unwrap();
        db.execute_batch(include_str!("schema.sql")).unwrap();
        db.execute_batch(
            "INSERT INTO settings VALUES(1,2,1,0,'未发送',0);
        INSERT INTO tags VALUES(1,'工作'),(2,'生活'),(3,'随想');
        INSERT INTO notes VALUES(0,'旧版本',2,0,0,1),(1,'草稿',NULL,1,0,0);",
        )
        .unwrap();
        drop(db);
        let open = || Store::open(d.path().into()).unwrap();
        let (mut s, mut b) = open();
        assert_eq!(b.visible(), [1]);
        assert_eq!(b.draft, "未发送");
        assert_eq!(b.items[1].text, "旧版本");
        b.items[1].remind_at = Some(90);
        b.items[1].deleted_at = Some(20);
        s.save(&b).unwrap();
        drop(s);
        let (mut s, mut b) = open();
        assert_eq!(b.next_alarm(), None);
        assert!(b.visible().is_empty());
        assert_eq!(b.search(Scope::Trash, "旧"), [1]);
        b.items[1].restore(30);
        assert_eq!(b.next_alarm(), Some((90, 1)));
        b.items.remove(0);
        s.save(&b).unwrap();
        drop(s);
        assert_eq!(open().1, b);
    }
    #[test]
    fn search_and_schedule() {
        let mut b = Book::default();
        for (i, t) in ["测试\nRust + SQL", "已完成", "图谱", "已删除"]
            .iter()
            .enumerate()
        {
            b.items.push(Entry {
                text: t.to_string(),
                tag: 1,
                remind_at: Some(50 - i as i64),
                ..Default::default()
            });
        }
        b.items[1].complete();
        b.items[3].deleted_at = Some(25);
        b.filter = 2;
        assert_eq!(b.search(Scope::All, "测 工作 RUST +"), [0]);
        assert_eq!(b.search(Scope::All, "完成"), [1]);
        assert_eq!(b.search(Scope::Scheduled, ""), [2, 0]);
        assert_eq!(b.next_alarm(), Some((48, 2)));
        assert!(b.search(Scope::All, "删除").is_empty());
        b.items[3].restore(90);
        assert_eq!(b.items[3].pending(), None);
        b.items[2].complete();
        assert_eq!(b.next_alarm(), Some((50, 0)));
    }
}
