-- Copie initiale (#1227) : chaque ligne qui existait avant la migration 0098 entre dans sync_log, pour que
-- GET /api/sync/maps/{mid}?depuis=0 rende toute la map. Mêmes tables et même map_id que server/src/sync.rs, dans
-- l'ordre de cette liste (les parents avant leurs enfants). Une ligne déjà notée depuis 0098 n'est pas notée deux fois.

INSERT INTO sync_log (map_id, tbl, uid, op, version)
  SELECT x.map_id, 'tasks', x.sync_uid, 'insert', x.sync_version FROM tasks x
  WHERE x.sync_uid IS NOT NULL AND NOT EXISTS (SELECT 1 FROM sync_log l WHERE l.tbl = 'tasks' AND l.uid = x.sync_uid)
  ORDER BY x.rowid;
INSERT INTO sync_log (map_id, tbl, uid, op, version)
  SELECT (SELECT map_id FROM tasks WHERE id = x.task_id), 'task_deps', x.sync_uid, 'insert', x.sync_version FROM task_deps x
  WHERE x.sync_uid IS NOT NULL AND NOT EXISTS (SELECT 1 FROM sync_log l WHERE l.tbl = 'task_deps' AND l.uid = x.sync_uid)
  ORDER BY x.rowid;
INSERT INTO sync_log (map_id, tbl, uid, op, version)
  SELECT (SELECT map_id FROM tasks WHERE id = x.task_id), 'subtasks', x.sync_uid, 'insert', x.sync_version FROM subtasks x
  WHERE x.sync_uid IS NOT NULL AND NOT EXISTS (SELECT 1 FROM sync_log l WHERE l.tbl = 'subtasks' AND l.uid = x.sync_uid)
  ORDER BY x.rowid;
INSERT INTO sync_log (map_id, tbl, uid, op, version)
  SELECT x.map_id, 'comments', x.sync_uid, 'insert', x.sync_version FROM comments x
  WHERE x.sync_uid IS NOT NULL AND NOT EXISTS (SELECT 1 FROM sync_log l WHERE l.tbl = 'comments' AND l.uid = x.sync_uid)
  ORDER BY x.rowid;
INSERT INTO sync_log (map_id, tbl, uid, op, version)
  SELECT (SELECT map_id FROM tasks WHERE id = x.task_id), 'task_events', x.sync_uid, 'insert', x.sync_version FROM task_events x
  WHERE x.sync_uid IS NOT NULL AND NOT EXISTS (SELECT 1 FROM sync_log l WHERE l.tbl = 'task_events' AND l.uid = x.sync_uid)
  ORDER BY x.rowid;
INSERT INTO sync_log (map_id, tbl, uid, op, version)
  SELECT (SELECT map_id FROM tasks WHERE id = x.task_id), 'task_progress', x.sync_uid, 'insert', x.sync_version FROM task_progress x
  WHERE x.sync_uid IS NOT NULL AND NOT EXISTS (SELECT 1 FROM sync_log l WHERE l.tbl = 'task_progress' AND l.uid = x.sync_uid)
  ORDER BY x.rowid;
INSERT INTO sync_log (map_id, tbl, uid, op, version)
  SELECT x.map_id, 'deleted_tasks', x.sync_uid, 'insert', x.sync_version FROM deleted_tasks x
  WHERE x.sync_uid IS NOT NULL AND NOT EXISTS (SELECT 1 FROM sync_log l WHERE l.tbl = 'deleted_tasks' AND l.uid = x.sync_uid)
  ORDER BY x.rowid;
INSERT INTO sync_log (map_id, tbl, uid, op, version)
  SELECT x.map_id, 'milestones', x.sync_uid, 'insert', x.sync_version FROM milestones x
  WHERE x.sync_uid IS NOT NULL AND NOT EXISTS (SELECT 1 FROM sync_log l WHERE l.tbl = 'milestones' AND l.uid = x.sync_uid)
  ORDER BY x.rowid;
INSERT INTO sync_log (map_id, tbl, uid, op, version)
  SELECT x.map_id, 'pages', x.sync_uid, 'insert', x.sync_version FROM pages x
  WHERE x.sync_uid IS NOT NULL AND NOT EXISTS (SELECT 1 FROM sync_log l WHERE l.tbl = 'pages' AND l.uid = x.sync_uid)
  ORDER BY x.rowid;
INSERT INTO sync_log (map_id, tbl, uid, op, version)
  SELECT (SELECT map_id FROM pages WHERE id = x.page_id), 'page_versions', x.sync_uid, 'insert', x.sync_version FROM page_versions x
  WHERE x.sync_uid IS NOT NULL AND NOT EXISTS (SELECT 1 FROM sync_log l WHERE l.tbl = 'page_versions' AND l.uid = x.sync_uid)
  ORDER BY x.rowid;
INSERT INTO sync_log (map_id, tbl, uid, op, version)
  SELECT x.map_id, 'boards', x.sync_uid, 'insert', x.sync_version FROM boards x
  WHERE x.sync_uid IS NOT NULL AND NOT EXISTS (SELECT 1 FROM sync_log l WHERE l.tbl = 'boards' AND l.uid = x.sync_uid)
  ORDER BY x.rowid;
INSERT INTO sync_log (map_id, tbl, uid, op, version)
  SELECT x.map_id, 'plan_floors', x.sync_uid, 'insert', x.sync_version FROM plan_floors x
  WHERE x.sync_uid IS NOT NULL AND NOT EXISTS (SELECT 1 FROM sync_log l WHERE l.tbl = 'plan_floors' AND l.uid = x.sync_uid)
  ORDER BY x.rowid;
INSERT INTO sync_log (map_id, tbl, uid, op, version)
  SELECT x.map_id, 'plan_objects', x.sync_uid, 'insert', x.sync_version FROM plan_objects x
  WHERE x.sync_uid IS NOT NULL AND NOT EXISTS (SELECT 1 FROM sync_log l WHERE l.tbl = 'plan_objects' AND l.uid = x.sync_uid)
  ORDER BY x.rowid;
INSERT INTO sync_log (map_id, tbl, uid, op, version)
  SELECT x.map_id, 'plan_validations', x.sync_uid, 'insert', x.sync_version FROM plan_validations x
  WHERE x.sync_uid IS NOT NULL AND NOT EXISTS (SELECT 1 FROM sync_log l WHERE l.tbl = 'plan_validations' AND l.uid = x.sync_uid)
  ORDER BY x.rowid;
INSERT INTO sync_log (map_id, tbl, uid, op, version)
  SELECT x.map_id, 'style_briefs', x.sync_uid, 'insert', x.sync_version FROM style_briefs x
  WHERE x.sync_uid IS NOT NULL AND NOT EXISTS (SELECT 1 FROM sync_log l WHERE l.tbl = 'style_briefs' AND l.uid = x.sync_uid)
  ORDER BY x.rowid;
INSERT INTO sync_log (map_id, tbl, uid, op, version)
  SELECT x.map_id, 'style_refs', x.sync_uid, 'insert', x.sync_version FROM style_refs x
  WHERE x.sync_uid IS NOT NULL AND NOT EXISTS (SELECT 1 FROM sync_log l WHERE l.tbl = 'style_refs' AND l.uid = x.sync_uid)
  ORDER BY x.rowid;
INSERT INTO sync_log (map_id, tbl, uid, op, version)
  SELECT x.map_id, 'scenarios', x.sync_uid, 'insert', x.sync_version FROM scenarios x
  WHERE x.sync_uid IS NOT NULL AND NOT EXISTS (SELECT 1 FROM sync_log l WHERE l.tbl = 'scenarios' AND l.uid = x.sync_uid)
  ORDER BY x.rowid;
INSERT INTO sync_log (map_id, tbl, uid, op, version)
  SELECT (SELECT map_id FROM scenarios WHERE id = x.scenario_id), 'scenario_steps', x.sync_uid, 'insert', x.sync_version FROM scenario_steps x
  WHERE x.sync_uid IS NOT NULL AND NOT EXISTS (SELECT 1 FROM sync_log l WHERE l.tbl = 'scenario_steps' AND l.uid = x.sync_uid)
  ORDER BY x.rowid;
INSERT INTO sync_log (map_id, tbl, uid, op, version)
  SELECT x.map_id, 'map_questions', x.sync_uid, 'insert', x.sync_version FROM map_questions x
  WHERE x.sync_uid IS NOT NULL AND NOT EXISTS (SELECT 1 FROM sync_log l WHERE l.tbl = 'map_questions' AND l.uid = x.sync_uid)
  ORDER BY x.rowid;
INSERT INTO sync_log (map_id, tbl, uid, op, version)
  SELECT x.map_id, 'level_audits', x.sync_uid, 'insert', x.sync_version FROM level_audits x
  WHERE x.sync_uid IS NOT NULL AND NOT EXISTS (SELECT 1 FROM sync_log l WHERE l.tbl = 'level_audits' AND l.uid = x.sync_uid)
  ORDER BY x.rowid;
INSERT INTO sync_log (map_id, tbl, uid, op, version)
  SELECT x.map_id, 'map_thumbnails', x.sync_uid, 'insert', x.sync_version FROM map_thumbnails x
  WHERE x.sync_uid IS NOT NULL AND NOT EXISTS (SELECT 1 FROM sync_log l WHERE l.tbl = 'map_thumbnails' AND l.uid = x.sync_uid)
  ORDER BY x.rowid;
INSERT INTO sync_log (map_id, tbl, uid, op, version)
  SELECT x.map_id, 'uefn_actions', x.sync_uid, 'insert', x.sync_version FROM uefn_actions x
  WHERE x.sync_uid IS NOT NULL AND NOT EXISTS (SELECT 1 FROM sync_log l WHERE l.tbl = 'uefn_actions' AND l.uid = x.sync_uid)
  ORDER BY x.rowid;
INSERT INTO sync_log (map_id, tbl, uid, op, version)
  SELECT x.map_id, 'verse_files', x.sync_uid, 'insert', x.sync_version FROM verse_files x
  WHERE x.sync_uid IS NOT NULL AND NOT EXISTS (SELECT 1 FROM sync_log l WHERE l.tbl = 'verse_files' AND l.uid = x.sync_uid)
  ORDER BY x.rowid;
INSERT INTO sync_log (map_id, tbl, uid, op, version)
  SELECT x.map_id, 'verse_versions', x.sync_uid, 'insert', x.sync_version FROM verse_versions x
  WHERE x.sync_uid IS NOT NULL AND NOT EXISTS (SELECT 1 FROM sync_log l WHERE l.tbl = 'verse_versions' AND l.uid = x.sync_uid)
  ORDER BY x.rowid;
INSERT INTO sync_log (map_id, tbl, uid, op, version)
  SELECT x.map_id, 'island_captures', x.sync_uid, 'insert', x.sync_version FROM island_captures x
  WHERE x.sync_uid IS NOT NULL AND NOT EXISTS (SELECT 1 FROM sync_log l WHERE l.tbl = 'island_captures' AND l.uid = x.sync_uid)
  ORDER BY x.rowid;
INSERT INTO sync_log (map_id, tbl, uid, op, version)
  SELECT x.map_id, 'studio3d_modeles', x.sync_uid, 'insert', x.sync_version FROM studio3d_modeles x
  WHERE x.sync_uid IS NOT NULL AND NOT EXISTS (SELECT 1 FROM sync_log l WHERE l.tbl = 'studio3d_modeles' AND l.uid = x.sync_uid)
  ORDER BY x.rowid;
