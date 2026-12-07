-- #1028 : pièces du kit cartoon (#1021) importées dans le projet UEFN d'une map : chemin du mesh dans le projet (propre
-- au projet, choisi à l'import) et bornes en cm dans les axes d'UEFN, pour build_modular et dress_zone en mode custom.
CREATE TABLE kit_cartoon_pieces (
    map_id INTEGER NOT NULL REFERENCES maps(id) ON DELETE CASCADE,
    piece TEXT NOT NULL,
    mesh TEXT NOT NULL,
    bounds TEXT NOT NULL,
    created_at TEXT NOT NULL DEFAULT (datetime('now')),
    PRIMARY KEY (map_id, piece)
);
