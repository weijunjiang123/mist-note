use chrono::{Local, TimeZone};
use mist_note::{mcp, model::*};
use serde_json::{json, Value};
use std::path::Path;
fn call(dir: &Path, write: bool, name: &str, arguments: Value) -> Value {
    let req = json!({"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":name,"arguments":arguments}});
    let input = format!(
        "{}\n{}\n{}\n",
        json!({"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18"}}),
        json!({"jsonrpc":"2.0","method":"notifications/initialized"}),
        req
    );
    let mut out = Vec::new();
    mcp::serve(input.as_bytes(), &mut out, dir, write).unwrap();
    let text = String::from_utf8(out).unwrap();
    assert_eq!(text.lines().count(), 2);
    let reply: Value = serde_json::from_str(text.lines().nth(1).unwrap()).unwrap();
    if reply.get("error").is_some() || reply["result"]["isError"] == true {
        return reply;
    }
    serde_json::from_str(reply["result"]["content"][0]["text"].as_str().unwrap()).unwrap()
}
#[test]
fn permissions_and_isolation() {
    let d = tempfile::tempdir().unwrap();
    let (mut store, mut b) = Store::open(d.path().into()).unwrap();
    b.draft = "draft".into();
    b.items.push(Entry {
        deleted_at: Some(1),
        text: "trashed".into(),
        ..Default::default()
    });
    store.save(&b).unwrap();
    assert_eq!(call(d.path(), false, "list_notes", json!({}))["total"], 0);
    assert_eq!(
        call(d.path(), false, "get_note", json!({"id":b.items[0].uid}))["result"]["isError"],
        true
    );
    for (write, tool, arg) in [
        (false, "create_note", json!({"text":"blocked"})),
        (true, "create_note", json!({"text":"bad","tag":4})),
        (true, "delete_note", json!({})),
        (true, "list_notes", json!({"limit":0})),
    ] {
        assert_eq!(call(d.path(), write, tool, arg)["error"]["code"], -32602)
    }
    assert_eq!(
        call(d.path(), true, "rename_tag", json!({"tag":2,"name":"工作"}))["result"]["isError"],
        true
    );
    assert_eq!(
        call(d.path(), true, "rename_tag", json!({"tag":2,"name":"读书"}))["tags"][1]["name"],
        "读书"
    );
    assert_eq!(
        call(d.path(), false, "list_tags", json!({}))["tags"][1]["name"],
        "读书"
    );
}
#[test]
fn desktop_and_mcp_merge_and_reopen() {
    let d = tempfile::tempdir().unwrap();
    let dir = d.path();
    let (mut s, mut b) = Store::open(dir.into()).unwrap();
    b.draft = "会议".into();
    b.add();
    s.save(&b).unwrap();
    let id = b.items[0].uid.clone();
    let second = call(dir, true, "create_note", json!({"text":"另一条","tag":2}))["id"].clone();
    let result = call(
        dir,
        true,
        "update_note",
        json!({"id":id,"done":true,"tag":3}),
    );
    assert!(result["completed_at"].is_string());
    b.items[0].text = "周会".into();
    b.draft = "保留的草稿".into();
    s.save(&b).unwrap();
    assert!(s.refresh(&mut b).unwrap());
    assert_eq!(b.items.len(), 2);
    assert_eq!(b.items[1].tag, 3);
    assert_eq!(b.items[0].uid, second);
    assert!(b.items[1].done);
    let date = b.items[1].finished().unwrap().date_naive().to_string();
    let list = call(dir, false, "list_completed", json!({"date":date}));
    assert_eq!(list["items"][0]["text"], "周会");
    assert_eq!(list["items"][0]["id"], id);
    b.items.remove(0);
    s.save(&b).unwrap();
    drop(s);
    let (_, fresh) = Store::open(dir.into()).unwrap();
    assert_eq!(fresh, b);
    assert_eq!(
        call(dir, true, "update_note", json!({"id":id,"done":false}))["completed_at"],
        Value::Null
    );
}
#[test]
fn same_text_conflict_retains_both_versions() {
    let d = tempfile::tempdir().unwrap();
    let (mut s, mut b) = Store::open(d.path().into()).unwrap();
    b.draft = "original".into();
    b.add();
    s.save(&b).unwrap();
    call(
        d.path(),
        true,
        "update_note",
        json!({"id":b.items[0].uid,"text":"remote"}),
    );
    b.items[0].text = "local".into();
    s.save(&b).unwrap();
    s.refresh(&mut b).unwrap();
    assert_eq!(b.items[0].text, "local");
    assert_eq!(b.items[1].text, "remote");
    assert_ne!(b.items[0].uid, b.items[1].uid);
}
#[test]
fn dates_sort_and_exclude_trash() {
    let mut b = Book::default();
    let day = Local
        .with_ymd_and_hms(2026, 1, 15, 0, 0, 0)
        .single()
        .unwrap();
    for delta in [60, -1, 0, 120] {
        let mut e = Entry::default();
        e.set_done(true, day.timestamp() + delta);
        b.items.push(e)
    }
    b.items[3].deleted_at = Some(1);
    b.items.push(Entry {
        done: true,
        ..Default::default()
    });
    assert_eq!(b.day(Some(day.date_naive())), [2, 0]);
    assert_eq!(b.day(day.date_naive().pred_opt()), [1]);
    assert_eq!(b.day(None), [4]);
}
#[test]
fn migrates_existing_v2_without_inventing_completion_time() {
    let d = tempfile::tempdir().unwrap();
    let db = rusqlite::Connection::open(d.path().join("notes.sqlite3")).unwrap();
    db.execute_batch(include_str!("../src/schema.sql")).unwrap();
    db.execute_batch(include_str!("../src/migration_2.sql"))
        .unwrap();
    db.execute_batch(
        "INSERT INTO tags VALUES(1,'工作'),(2,'生活'),(3,'灵感');
    INSERT INTO settings VALUES(1,0,1,0,'',0);
    INSERT INTO notes VALUES(0,'旧任务',1,0,1,0,NULL,NULL);",
    )
    .unwrap();
    drop(db);
    let (s, b) = Store::open(d.path().into()).unwrap();
    assert_eq!(b.day(None), [0]);
    drop(s);
    assert_eq!(b, Store::open(d.path().into()).unwrap().1);
}
