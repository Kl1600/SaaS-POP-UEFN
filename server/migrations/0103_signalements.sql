-- Signalements des testeurs (#1343) : « Signaler un problème » dans POP Forge, lus dans l'administration du site.
-- `capture` : image collée ou jointe (data URL réduite par Forge) ; `journal` : dernières lignes du journal de Forge,
-- seulement si le testeur l'a coché ; `etat` : « nouveau » ou « traite ».
CREATE TABLE signalements (
  id INTEGER PRIMARY KEY,
  user_id INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
  texte TEXT NOT NULL,
  capture TEXT,
  journal TEXT,
  version TEXT NOT NULL DEFAULT '',
  ecran TEXT NOT NULL DEFAULT '',
  map_id INTEGER REFERENCES maps(id) ON DELETE SET NULL,
  etat TEXT NOT NULL DEFAULT 'nouveau',
  created_at TEXT NOT NULL DEFAULT (datetime('now'))
);
CREATE INDEX signalements_date ON signalements(created_at);
