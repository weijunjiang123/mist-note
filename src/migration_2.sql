ALTER TABLE notes ADD COLUMN deleted_at INTEGER;
ALTER TABLE notes ADD COLUMN remind_at INTEGER;
PRAGMA user_version = 2;
