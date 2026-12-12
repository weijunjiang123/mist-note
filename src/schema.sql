CREATE TABLE tags(
    id INTEGER PRIMARY KEY CHECK(id BETWEEN 1 AND 3),
    name TEXT NOT NULL
);
CREATE TABLE notes(
    slot INTEGER PRIMARY KEY CHECK(slot >= 0),
    body TEXT NOT NULL,
    tag_id INTEGER REFERENCES tags(id),
    memo INTEGER NOT NULL CHECK(memo IN (0,1)),
    done INTEGER NOT NULL CHECK(done IN (0,1)),
    star INTEGER NOT NULL CHECK(star IN (0,1))
);
CREATE TABLE settings(
    id INTEGER PRIMARY KEY CHECK(id=1),
    selected INTEGER NOT NULL CHECK(selected BETWEEN 0 AND 3),
    pin INTEGER NOT NULL CHECK(pin IN (0,1)),
    mini INTEGER NOT NULL CHECK(mini IN (0,1)),
    draft TEXT NOT NULL,
    memo INTEGER NOT NULL CHECK(memo IN (0,1))
);
PRAGMA user_version = 1;
