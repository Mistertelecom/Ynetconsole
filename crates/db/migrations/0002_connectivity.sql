-- Compatibilidade com SSH antigo (opcional, por dispositivo) e chaves de servidor confiadas.

ALTER TABLE devices ADD COLUMN legacy_ssh INTEGER NOT NULL DEFAULT 0 CHECK (legacy_ssh IN (0, 1));

-- A chave pública não é segredo. Uma por endereço: chave diferente é bloqueada.
CREATE TABLE known_hosts (
    host        TEXT NOT NULL COLLATE NOCASE,
    port        INTEGER NOT NULL CHECK (port BETWEEN 1 AND 65535),
    algorithm   TEXT NOT NULL,
    public_key  TEXT NOT NULL,
    fingerprint TEXT NOT NULL,
    created_at  INTEGER NOT NULL,
    PRIMARY KEY (host, port)
) STRICT, WITHOUT ROWID;
