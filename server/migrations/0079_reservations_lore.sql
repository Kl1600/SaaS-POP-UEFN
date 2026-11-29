-- #786 : fichiers de la map réservés dans Lore, tels que les relais les voient dans UEFN, avec l'heure où POP les a vus
-- réservés pour la première fois (pour prévenir d'une réservation de plus de 2 h sans check-in).
CREATE TABLE lore_reservations (
  map_id INTEGER NOT NULL REFERENCES maps(id) ON DELETE CASCADE,
  file TEXT NOT NULL,
  name TEXT NOT NULL DEFAULT '',
  by_name TEXT NOT NULL DEFAULT '',
  since TEXT NOT NULL DEFAULT (datetime('now')),
  PRIMARY KEY (map_id, file)
);
