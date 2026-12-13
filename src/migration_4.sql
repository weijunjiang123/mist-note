ALTER TABLE notes ADD COLUMN progress TEXT NOT NULL DEFAULT '[]';
PRAGMA user_version=4;
