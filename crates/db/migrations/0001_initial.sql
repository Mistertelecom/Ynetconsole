-- Datas em milissegundos desde 1970 (UTC). Segredos nunca ficam neste banco:
-- `has_secret` só indica que existe um item no cofre do sistema.

CREATE TABLE device_groups (
    id         TEXT PRIMARY KEY NOT NULL,
    parent_id  TEXT REFERENCES device_groups (id) ON DELETE RESTRICT,
    name       TEXT NOT NULL CHECK (length(name) BETWEEN 1 AND 64),
    created_at INTEGER NOT NULL,
    updated_at INTEGER NOT NULL,
    CHECK (parent_id IS NULL OR parent_id <> id)
) STRICT;

CREATE UNIQUE INDEX ux_device_groups_sibling_name
    ON device_groups (ifnull(parent_id, ''), name COLLATE NOCASE);
CREATE INDEX ix_device_groups_parent ON device_groups (parent_id);

CREATE TABLE credentials (
    id               TEXT PRIMARY KEY NOT NULL,
    name             TEXT NOT NULL CHECK (length(name) BETWEEN 1 AND 64),
    username         TEXT NOT NULL,
    auth_method      TEXT NOT NULL CHECK (auth_method IN ('password', 'private_key')),
    private_key_path TEXT,
    has_secret       INTEGER NOT NULL DEFAULT 0 CHECK (has_secret IN (0, 1)),
    created_at       INTEGER NOT NULL,
    updated_at       INTEGER NOT NULL,
    CHECK (auth_method <> 'private_key' OR private_key_path IS NOT NULL)
) STRICT;

CREATE UNIQUE INDEX ux_credentials_name ON credentials (name COLLATE NOCASE);

CREATE TABLE devices (
    id                   TEXT PRIMARY KEY NOT NULL,
    group_id             TEXT REFERENCES device_groups (id) ON DELETE SET NULL,
    credential_id        TEXT REFERENCES credentials (id) ON DELETE RESTRICT,
    name                 TEXT NOT NULL CHECK (length(name) BETWEEN 1 AND 100),
    host                 TEXT NOT NULL CHECK (length(host) BETWEEN 1 AND 254),
    port                 INTEGER NOT NULL CHECK (port BETWEEN 1 AND 65535),
    protocol             TEXT NOT NULL CHECK (protocol IN ('ssh', 'telnet')),
    username             TEXT NOT NULL,
    auth_method          TEXT NOT NULL CHECK (auth_method IN ('password', 'private_key')),
    private_key_path     TEXT,
    has_secret           INTEGER NOT NULL DEFAULT 0 CHECK (has_secret IN (0, 1)),
    description          TEXT NOT NULL,
    vendor               TEXT NOT NULL,
    model                TEXT NOT NULL,
    color                TEXT,
    connect_timeout_secs INTEGER NOT NULL CHECK (connect_timeout_secs BETWEEN 1 AND 600),
    keepalive_secs       INTEGER NOT NULL CHECK (keepalive_secs BETWEEN 0 AND 3600),
    host_key_policy      TEXT NOT NULL CHECK (host_key_policy IN ('ask', 'strict')),
    terminal_type        TEXT NOT NULL,
    charset              TEXT NOT NULL,
    created_at           INTEGER NOT NULL,
    updated_at           INTEGER NOT NULL
) STRICT;

CREATE INDEX ix_devices_group ON devices (group_id);
CREATE INDEX ix_devices_credential ON devices (credential_id);
CREATE INDEX ix_devices_name ON devices (name COLLATE NOCASE);
CREATE INDEX ix_devices_host ON devices (host COLLATE NOCASE);

CREATE TABLE device_tags (
    device_id TEXT NOT NULL REFERENCES devices (id) ON DELETE CASCADE,
    tag       TEXT NOT NULL COLLATE NOCASE CHECK (length(tag) BETWEEN 1 AND 32),
    position  INTEGER NOT NULL,
    PRIMARY KEY (device_id, tag)
) STRICT, WITHOUT ROWID;

CREATE INDEX ix_device_tags_tag ON device_tags (tag);

CREATE TABLE favorites (
    device_id  TEXT PRIMARY KEY NOT NULL REFERENCES devices (id) ON DELETE CASCADE,
    created_at INTEGER NOT NULL
) STRICT, WITHOUT ROWID;

-- Preenchida a partir da fase de conectividade. Nome e host são copiados para
-- o histórico sobreviver à exclusão do dispositivo.
CREATE TABLE connection_history (
    id            INTEGER PRIMARY KEY,
    device_id     TEXT REFERENCES devices (id) ON DELETE SET NULL,
    device_name   TEXT NOT NULL,
    host          TEXT NOT NULL,
    port          INTEGER NOT NULL,
    protocol      TEXT NOT NULL CHECK (protocol IN ('ssh', 'telnet')),
    started_at    INTEGER NOT NULL,
    connected_at  INTEGER,
    ended_at      INTEGER,
    outcome       TEXT CHECK (outcome IN ('closed', 'dropped', 'auth_failed', 'failed')),
    error_message TEXT
) STRICT;

CREATE INDEX ix_connection_history_device ON connection_history (device_id, started_at);
CREATE INDEX ix_connection_history_started ON connection_history (started_at);

CREATE TABLE command_history (
    id          INTEGER PRIMARY KEY,
    device_id   TEXT NOT NULL REFERENCES devices (id) ON DELETE CASCADE,
    command     TEXT NOT NULL,
    executed_at INTEGER NOT NULL
) STRICT;

CREATE INDEX ix_command_history_device ON command_history (device_id, executed_at);

CREATE TABLE application_settings (
    key        TEXT PRIMARY KEY NOT NULL,
    value      TEXT NOT NULL,
    updated_at INTEGER NOT NULL
) STRICT, WITHOUT ROWID;
