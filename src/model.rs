use serde::{Deserialize, Serialize};
use std::{
    fs::{self, File},
    io,
    path::PathBuf,
};
#[derive(Default, Clone, Serialize, Deserialize, PartialEq, Debug)]
pub struct Entry {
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
        self.done = !self.done;
        self.remind_at = None;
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

pub struct Store {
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
        .prepare("SELECT slot,body,coalesce(tag_id,0),memo,done,star,deleted_at,remind_at FROM notes ORDER BY slot")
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
        "INSERT OR REPLACE INTO notes(slot,body,tag_id,memo,done,star,deleted_at,remind_at) VALUES(?,?,?,?,?,?,?,?)",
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
            e.remind_at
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
                write_changes(&tx, None, &legacy).map_err(db_error)?;
                if load(&tx)? != legacy {
                    return Err(invalid());
                }
                tx.commit().map_err(db_error)?;
            }
            1 => {
                let tx = db.transaction().map_err(db_error)?;
                tx.execute_batch(include_str!("migration_2.sql"))
                    .map_err(db_error)?;
                load(&tx)?;
                tx.commit().map_err(db_error)?;
            }
            2 => {}
            _ => return Err(invalid()),
        }
        let b = load(&db)?;
        Ok((
            Self {
                db,
                saved: b.clone(),
                _lock: lock,
            },
            b,
        ))
    }
    pub fn save(&mut self, b: &Book) -> io::Result<()> {
        if self.saved == *b {
            return Ok(());
        }
        let tx = self.db.transaction().map_err(db_error)?;
        write_changes(&tx, Some(&self.saved), b).map_err(db_error)?;
        tx.commit().map_err(db_error)?;
        self.saved.clone_from(b);
        Ok(())
    }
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
