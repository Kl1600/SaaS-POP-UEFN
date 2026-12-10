-- Synchronisation entre POP Forge et le VPS (#1213, KB/ARCHI-FORGE-LOCAL.md §5.1).
-- Chaque table partagée ou produite sur le PC reçoit :
--   sync_uid     identité de la ligne, la même dans les deux bases (les id entiers restent propres à chaque base) ;
--   sync_version incrémentée à chaque modification (« version » existe déjà avec un autre sens dans pages et
--                plan_validations, d'où le préfixe) ;
--   sync_at      date de la dernière modification vue par la synchronisation.
-- Les triggers qui remplissent sync_uid, sync_version et sync_log sont créés par server/src/sync.rs (même liste
-- de tables), au démarrage. uefn_state n'y est pas : c'est un instantané du niveau, remplacé en entier.

ALTER TABLE tasks ADD COLUMN sync_uid TEXT;
ALTER TABLE tasks ADD COLUMN sync_version INTEGER NOT NULL DEFAULT 1;
ALTER TABLE tasks ADD COLUMN sync_at TEXT;
UPDATE tasks SET sync_uid = lower(hex(randomblob(16))), sync_at = datetime('now');
CREATE UNIQUE INDEX tasks_sync_uid ON tasks(sync_uid);

ALTER TABLE task_deps ADD COLUMN sync_uid TEXT;
ALTER TABLE task_deps ADD COLUMN sync_version INTEGER NOT NULL DEFAULT 1;
ALTER TABLE task_deps ADD COLUMN sync_at TEXT;
UPDATE task_deps SET sync_uid = lower(hex(randomblob(16))), sync_at = datetime('now');
CREATE UNIQUE INDEX task_deps_sync_uid ON task_deps(sync_uid);

ALTER TABLE subtasks ADD COLUMN sync_uid TEXT;
ALTER TABLE subtasks ADD COLUMN sync_version INTEGER NOT NULL DEFAULT 1;
ALTER TABLE subtasks ADD COLUMN sync_at TEXT;
UPDATE subtasks SET sync_uid = lower(hex(randomblob(16))), sync_at = datetime('now');
CREATE UNIQUE INDEX subtasks_sync_uid ON subtasks(sync_uid);

ALTER TABLE comments ADD COLUMN sync_uid TEXT;
ALTER TABLE comments ADD COLUMN sync_version INTEGER NOT NULL DEFAULT 1;
ALTER TABLE comments ADD COLUMN sync_at TEXT;
UPDATE comments SET sync_uid = lower(hex(randomblob(16))), sync_at = datetime('now');
CREATE UNIQUE INDEX comments_sync_uid ON comments(sync_uid);

ALTER TABLE task_events ADD COLUMN sync_uid TEXT;
ALTER TABLE task_events ADD COLUMN sync_version INTEGER NOT NULL DEFAULT 1;
ALTER TABLE task_events ADD COLUMN sync_at TEXT;
UPDATE task_events SET sync_uid = lower(hex(randomblob(16))), sync_at = datetime('now');
CREATE UNIQUE INDEX task_events_sync_uid ON task_events(sync_uid);

ALTER TABLE task_progress ADD COLUMN sync_uid TEXT;
ALTER TABLE task_progress ADD COLUMN sync_version INTEGER NOT NULL DEFAULT 1;
ALTER TABLE task_progress ADD COLUMN sync_at TEXT;
UPDATE task_progress SET sync_uid = lower(hex(randomblob(16))), sync_at = datetime('now');
CREATE UNIQUE INDEX task_progress_sync_uid ON task_progress(sync_uid);

ALTER TABLE deleted_tasks ADD COLUMN sync_uid TEXT;
ALTER TABLE deleted_tasks ADD COLUMN sync_version INTEGER NOT NULL DEFAULT 1;
ALTER TABLE deleted_tasks ADD COLUMN sync_at TEXT;
UPDATE deleted_tasks SET sync_uid = lower(hex(randomblob(16))), sync_at = datetime('now');
CREATE UNIQUE INDEX deleted_tasks_sync_uid ON deleted_tasks(sync_uid);

ALTER TABLE milestones ADD COLUMN sync_uid TEXT;
ALTER TABLE milestones ADD COLUMN sync_version INTEGER NOT NULL DEFAULT 1;
ALTER TABLE milestones ADD COLUMN sync_at TEXT;
UPDATE milestones SET sync_uid = lower(hex(randomblob(16))), sync_at = datetime('now');
CREATE UNIQUE INDEX milestones_sync_uid ON milestones(sync_uid);

ALTER TABLE pages ADD COLUMN sync_uid TEXT;
ALTER TABLE pages ADD COLUMN sync_version INTEGER NOT NULL DEFAULT 1;
ALTER TABLE pages ADD COLUMN sync_at TEXT;
UPDATE pages SET sync_uid = lower(hex(randomblob(16))), sync_at = datetime('now');
CREATE UNIQUE INDEX pages_sync_uid ON pages(sync_uid);

ALTER TABLE page_versions ADD COLUMN sync_uid TEXT;
ALTER TABLE page_versions ADD COLUMN sync_version INTEGER NOT NULL DEFAULT 1;
ALTER TABLE page_versions ADD COLUMN sync_at TEXT;
UPDATE page_versions SET sync_uid = lower(hex(randomblob(16))), sync_at = datetime('now');
CREATE UNIQUE INDEX page_versions_sync_uid ON page_versions(sync_uid);

ALTER TABLE boards ADD COLUMN sync_uid TEXT;
ALTER TABLE boards ADD COLUMN sync_version INTEGER NOT NULL DEFAULT 1;
ALTER TABLE boards ADD COLUMN sync_at TEXT;
UPDATE boards SET sync_uid = lower(hex(randomblob(16))), sync_at = datetime('now');
CREATE UNIQUE INDEX boards_sync_uid ON boards(sync_uid);

ALTER TABLE plan_floors ADD COLUMN sync_uid TEXT;
ALTER TABLE plan_floors ADD COLUMN sync_version INTEGER NOT NULL DEFAULT 1;
ALTER TABLE plan_floors ADD COLUMN sync_at TEXT;
UPDATE plan_floors SET sync_uid = lower(hex(randomblob(16))), sync_at = datetime('now');
CREATE UNIQUE INDEX plan_floors_sync_uid ON plan_floors(sync_uid);

ALTER TABLE plan_objects ADD COLUMN sync_uid TEXT;
ALTER TABLE plan_objects ADD COLUMN sync_version INTEGER NOT NULL DEFAULT 1;
ALTER TABLE plan_objects ADD COLUMN sync_at TEXT;
UPDATE plan_objects SET sync_uid = lower(hex(randomblob(16))), sync_at = datetime('now');
CREATE UNIQUE INDEX plan_objects_sync_uid ON plan_objects(sync_uid);

ALTER TABLE plan_validations ADD COLUMN sync_uid TEXT;
ALTER TABLE plan_validations ADD COLUMN sync_version INTEGER NOT NULL DEFAULT 1;
ALTER TABLE plan_validations ADD COLUMN sync_at TEXT;
UPDATE plan_validations SET sync_uid = lower(hex(randomblob(16))), sync_at = datetime('now');
CREATE UNIQUE INDEX plan_validations_sync_uid ON plan_validations(sync_uid);

ALTER TABLE style_briefs ADD COLUMN sync_uid TEXT;
ALTER TABLE style_briefs ADD COLUMN sync_version INTEGER NOT NULL DEFAULT 1;
ALTER TABLE style_briefs ADD COLUMN sync_at TEXT;
UPDATE style_briefs SET sync_uid = lower(hex(randomblob(16))), sync_at = datetime('now');
CREATE UNIQUE INDEX style_briefs_sync_uid ON style_briefs(sync_uid);

ALTER TABLE style_refs ADD COLUMN sync_uid TEXT;
ALTER TABLE style_refs ADD COLUMN sync_version INTEGER NOT NULL DEFAULT 1;
ALTER TABLE style_refs ADD COLUMN sync_at TEXT;
UPDATE style_refs SET sync_uid = lower(hex(randomblob(16))), sync_at = datetime('now');
CREATE UNIQUE INDEX style_refs_sync_uid ON style_refs(sync_uid);

ALTER TABLE scenarios ADD COLUMN sync_uid TEXT;
ALTER TABLE scenarios ADD COLUMN sync_version INTEGER NOT NULL DEFAULT 1;
ALTER TABLE scenarios ADD COLUMN sync_at TEXT;
UPDATE scenarios SET sync_uid = lower(hex(randomblob(16))), sync_at = datetime('now');
CREATE UNIQUE INDEX scenarios_sync_uid ON scenarios(sync_uid);

ALTER TABLE scenario_steps ADD COLUMN sync_uid TEXT;
ALTER TABLE scenario_steps ADD COLUMN sync_version INTEGER NOT NULL DEFAULT 1;
ALTER TABLE scenario_steps ADD COLUMN sync_at TEXT;
UPDATE scenario_steps SET sync_uid = lower(hex(randomblob(16))), sync_at = datetime('now');
CREATE UNIQUE INDEX scenario_steps_sync_uid ON scenario_steps(sync_uid);

ALTER TABLE map_questions ADD COLUMN sync_uid TEXT;
ALTER TABLE map_questions ADD COLUMN sync_version INTEGER NOT NULL DEFAULT 1;
ALTER TABLE map_questions ADD COLUMN sync_at TEXT;
UPDATE map_questions SET sync_uid = lower(hex(randomblob(16))), sync_at = datetime('now');
CREATE UNIQUE INDEX map_questions_sync_uid ON map_questions(sync_uid);

ALTER TABLE level_audits ADD COLUMN sync_uid TEXT;
ALTER TABLE level_audits ADD COLUMN sync_version INTEGER NOT NULL DEFAULT 1;
ALTER TABLE level_audits ADD COLUMN sync_at TEXT;
UPDATE level_audits SET sync_uid = lower(hex(randomblob(16))), sync_at = datetime('now');
CREATE UNIQUE INDEX level_audits_sync_uid ON level_audits(sync_uid);

ALTER TABLE map_thumbnails ADD COLUMN sync_uid TEXT;
ALTER TABLE map_thumbnails ADD COLUMN sync_version INTEGER NOT NULL DEFAULT 1;
ALTER TABLE map_thumbnails ADD COLUMN sync_at TEXT;
UPDATE map_thumbnails SET sync_uid = lower(hex(randomblob(16))), sync_at = datetime('now');
CREATE UNIQUE INDEX map_thumbnails_sync_uid ON map_thumbnails(sync_uid);

ALTER TABLE uefn_actions ADD COLUMN sync_uid TEXT;
ALTER TABLE uefn_actions ADD COLUMN sync_version INTEGER NOT NULL DEFAULT 1;
ALTER TABLE uefn_actions ADD COLUMN sync_at TEXT;
UPDATE uefn_actions SET sync_uid = lower(hex(randomblob(16))), sync_at = datetime('now');
CREATE UNIQUE INDEX uefn_actions_sync_uid ON uefn_actions(sync_uid);

ALTER TABLE verse_files ADD COLUMN sync_uid TEXT;
ALTER TABLE verse_files ADD COLUMN sync_version INTEGER NOT NULL DEFAULT 1;
ALTER TABLE verse_files ADD COLUMN sync_at TEXT;
UPDATE verse_files SET sync_uid = lower(hex(randomblob(16))), sync_at = datetime('now');
CREATE UNIQUE INDEX verse_files_sync_uid ON verse_files(sync_uid);

ALTER TABLE verse_versions ADD COLUMN sync_uid TEXT;
ALTER TABLE verse_versions ADD COLUMN sync_version INTEGER NOT NULL DEFAULT 1;
ALTER TABLE verse_versions ADD COLUMN sync_at TEXT;
UPDATE verse_versions SET sync_uid = lower(hex(randomblob(16))), sync_at = datetime('now');
CREATE UNIQUE INDEX verse_versions_sync_uid ON verse_versions(sync_uid);

ALTER TABLE island_captures ADD COLUMN sync_uid TEXT;
ALTER TABLE island_captures ADD COLUMN sync_version INTEGER NOT NULL DEFAULT 1;
ALTER TABLE island_captures ADD COLUMN sync_at TEXT;
UPDATE island_captures SET sync_uid = lower(hex(randomblob(16))), sync_at = datetime('now');
CREATE UNIQUE INDEX island_captures_sync_uid ON island_captures(sync_uid);

ALTER TABLE studio3d_modeles ADD COLUMN sync_uid TEXT;
ALTER TABLE studio3d_modeles ADD COLUMN sync_version INTEGER NOT NULL DEFAULT 1;
ALTER TABLE studio3d_modeles ADD COLUMN sync_at TEXT;
UPDATE studio3d_modeles SET sync_uid = lower(hex(randomblob(16))), sync_at = datetime('now');
CREATE UNIQUE INDEX studio3d_modeles_sync_uid ON studio3d_modeles(sync_uid);

-- Journal des changements : ce que Forge envoie au VPS et ce que le VPS renvoie à Forge (#1214).
-- map_id peut être NULL pour une ligne enfant supprimée en cascade avec son parent.
CREATE TABLE sync_log (
  seq INTEGER PRIMARY KEY AUTOINCREMENT,
  map_id INTEGER,
  tbl TEXT NOT NULL,
  uid TEXT NOT NULL,
  op TEXT NOT NULL CHECK (op IN ('insert', 'update', 'delete')),
  version INTEGER NOT NULL,
  at TEXT NOT NULL DEFAULT (datetime('now'))
);
CREATE INDEX sync_log_map ON sync_log(map_id, seq);

-- Pendant qu'il applique des changements reçus de l'autre base, le code de synchronisation met pause à 1 dans
-- sa transaction : les triggers ne journalisent pas, pour ne pas renvoyer ces changements d'où ils viennent.
CREATE TABLE sync_pause (
  id INTEGER PRIMARY KEY CHECK (id = 1),
  pause INTEGER NOT NULL DEFAULT 0
);
INSERT INTO sync_pause (id, pause) VALUES (1, 0);
