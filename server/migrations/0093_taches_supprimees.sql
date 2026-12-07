-- Tâches supprimées par une IA (#1054) : la tâche quitte le tableau aussitôt, mais une copie complète est gardée ici
-- (ligne de la tâche, dépendances dans les deux sens, sous-tâches, historique, notes de reprise) pour la restaurer
-- depuis le fil d'avancement. Son numéro n'est jamais redonné à une autre tâche de la map.
CREATE TABLE deleted_tasks (
    id INTEGER PRIMARY KEY,
    map_id INTEGER NOT NULL REFERENCES maps(id) ON DELETE CASCADE,
    number INTEGER NOT NULL,
    title TEXT NOT NULL,
    reason TEXT NOT NULL,
    replaced_by INTEGER,
    snapshot TEXT NOT NULL,
    deleted_by INTEGER REFERENCES users(id) ON DELETE SET NULL,
    agent_id INTEGER REFERENCES api_tokens(id) ON DELETE SET NULL,
    deleted_at TEXT NOT NULL DEFAULT (datetime('now')),
    restored_at TEXT,
    restored_by INTEGER REFERENCES users(id) ON DELETE SET NULL
);
CREATE INDEX deleted_tasks_map ON deleted_tasks(map_id, id);
