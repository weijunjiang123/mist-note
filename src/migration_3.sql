ALTER TABLE notes ADD COLUMN uid TEXT;
UPDATE notes SET uid=lower(hex(randomblob(16)));
CREATE UNIQUE INDEX notes_uid ON notes(uid);
ALTER TABLE notes ADD COLUMN completed_at INTEGER;
PRAGMA user_version=3;
