-- Envoi des changements de Forge au VPS (#1270, KB/ARCHI-FORGE-LOCAL.md §5).
-- sync_base : la dernière version de chaque ligne convenue avec le VPS (ligne en JSON, clés étrangères en sync_uid,
-- comme GET /api/sync/maps la rend). Forge compare la ligne actuelle à sa base pour savoir quels champs envoyer, et
-- avec quelle valeur d'avant. Vide sur le VPS.
CREATE TABLE sync_base (
  tbl TEXT NOT NULL,
  uid TEXT NOT NULL,
  version INTEGER NOT NULL,
  ligne TEXT NOT NULL,
  PRIMARY KEY (tbl, uid)
);

-- Conflits renvoyés par le VPS : le même champ changé dans Forge et par l'équipe. La valeur de Forge reste en local,
-- celle de l'équipe reste sur le VPS ; le champ n'est plus envoyé tant que le conflit attend (l'écran vient en #1217).
-- champ « * » : la ligne a été supprimée d'un côté et modifiée de l'autre.
CREATE TABLE sync_conflits (
  id INTEGER PRIMARY KEY,
  map_id INTEGER,
  tbl TEXT NOT NULL,
  uid TEXT NOT NULL,
  champ TEXT NOT NULL,
  mienne TEXT,
  equipe TEXT,
  at TEXT NOT NULL DEFAULT (datetime('now')),
  UNIQUE (tbl, uid, champ)
);

-- Dernier changement de sync_log envoyé, par map.
CREATE TABLE sync_envoi (
  map_id INTEGER PRIMARY KEY,
  seq INTEGER NOT NULL DEFAULT 0
);
