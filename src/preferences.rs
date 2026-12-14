use rusqlite::{Connection, OpenFlags};
use serde::{Deserialize, Serialize};
use std::path::Path;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Permission {
    Off,
    #[default]
    Read,
    Write,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Appearance {
    #[default]
    System,
    Light,
    Dark,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Preferences {
    pub theme: Appearance,
    pub reduced: bool,
    pub quit_on_close: bool,
    pub expand_completed: bool,
    pub mcp: Permission,
}
impl Preferences {
    pub(crate) fn load(db: &Connection) -> rusqlite::Result<Self> {
        let data: String = db.query_row("SELECT value FROM preferences WHERE id=1", [], |row| {
            row.get(0)
        })?;
        serde_json::from_str(&data).map_err(|_| rusqlite::Error::InvalidQuery)
    }
    pub fn config(self, exe: &Path) -> Option<String> {
        let args = match self.mcp {
            Permission::Off => return None,
            Permission::Read => vec!["--mcp"],
            Permission::Write => vec!["--mcp", "--allow-write"],
        };
        Some(
            serde_json::json!({"mcpServers":{"mist":{"command":exe.to_str()?,"args":args}}})
                .to_string(),
        )
    }
}
pub(crate) fn permission(dir: &Path) -> Permission {
    let path = dir.join("notes.sqlite3");
    if !path.exists() {
        return Permission::Read;
    }
    Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)
        .and_then(|db| Preferences::load(&db))
        .map_or(Permission::Off, |p| p.mcp)
}
