-- #1013 : réglages de la Game Jam (une seule ligne). Éteinte, la page /jam, le lien du menu et le code disparaissent.
CREATE TABLE IF NOT EXISTS jam (
  id INTEGER PRIMARY KEY CHECK (id = 1),
  active INTEGER NOT NULL DEFAULT 1,
  code TEXT NOT NULL DEFAULT 'JAM27',
  -- Début de la jam (compte à rebours du menu), période où le code marche, fin de Forge Pro offert.
  jam_start TEXT NOT NULL DEFAULT '2027-01-25 00:00:00',
  code_from TEXT NOT NULL DEFAULT '2026-12-05 00:00:00',
  code_until TEXT NOT NULL DEFAULT '2027-01-31 23:59:59',
  pro_until TEXT NOT NULL DEFAULT '2027-02-07 23:59:59',
  max_uses INTEGER,
  updated_at TEXT NOT NULL DEFAULT (datetime('now'))
);
INSERT OR IGNORE INTO jam (id) VALUES (1);
-- Code de jam utilisé à l'inscription (#1006), pour compter les utilisations.
ALTER TABLE users ADD COLUMN acces_jam TEXT;
