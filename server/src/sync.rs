//! Synchronisation entre POP Forge et le VPS (#1213, `KB/ARCHI-FORGE-LOCAL.md` §5.1).
//!
//! La migration 0098 ajoute `sync_uid`, `sync_version` et `sync_at` aux tables de [`TABLES`] et crée `sync_log`.
//! Ce module crée les triggers qui les tiennent à jour, sans changer les gestionnaires d'écriture :
//! - à l'insertion : un `sync_uid` est donné à la ligne s'il n'en a pas, et l'insertion est notée ;
//! - à la modification : `sync_version` augmente de 1, `sync_at` prend l'heure, et la modification est notée ;
//! - à la suppression : la suppression est notée (avec la version suivante).
//!
//! Quand `sync_pause.pause` vaut 1 (le code qui applique des changements reçus de l'autre base, dans sa
//! transaction), rien n'est noté ni incrémenté : la version reçue est écrite telle quelle.

/// Tables synchronisées, avec l'expression qui donne leur map (`{r}` = `NEW` ou `OLD`).
pub const TABLES: &[(&str, &str)] = &[
    ("tasks", "{r}.map_id"),
    (
        "task_deps",
        "(SELECT map_id FROM tasks WHERE id = {r}.task_id)",
    ),
    (
        "subtasks",
        "(SELECT map_id FROM tasks WHERE id = {r}.task_id)",
    ),
    ("comments", "{r}.map_id"),
    (
        "task_events",
        "(SELECT map_id FROM tasks WHERE id = {r}.task_id)",
    ),
    (
        "task_progress",
        "(SELECT map_id FROM tasks WHERE id = {r}.task_id)",
    ),
    ("deleted_tasks", "{r}.map_id"),
    ("milestones", "{r}.map_id"),
    ("pages", "{r}.map_id"),
    (
        "page_versions",
        "(SELECT map_id FROM pages WHERE id = {r}.page_id)",
    ),
    ("boards", "{r}.map_id"),
    ("plan_floors", "{r}.map_id"),
    ("plan_objects", "{r}.map_id"),
    ("plan_validations", "{r}.map_id"),
    ("style_briefs", "{r}.map_id"),
    ("style_refs", "{r}.map_id"),
    ("scenarios", "{r}.map_id"),
    (
        "scenario_steps",
        "(SELECT map_id FROM scenarios WHERE id = {r}.scenario_id)",
    ),
    ("map_questions", "{r}.map_id"),
    ("level_audits", "{r}.map_id"),
    ("map_thumbnails", "{r}.map_id"),
    ("uefn_actions", "{r}.map_id"),
    ("verse_files", "{r}.map_id"),
    ("verse_versions", "{r}.map_id"),
    ("island_captures", "{r}.map_id"),
    ("studio3d_modeles", "{r}.map_id"),
];

const ACTIF: &str = "(SELECT pause FROM sync_pause WHERE id = 1) = 0";

fn triggers(t: &str, map: &str) -> [String; 3] {
    let new = map.replace("{r}", "NEW");
    let old = map.replace("{r}", "OLD");
    [
        // L'UPDATE qui donne le sync_uid ne déclenche pas le trigger de modification : OLD.sync_uid y est NULL.
        format!(
            "CREATE TRIGGER sync_{t}_ins AFTER INSERT ON {t} BEGIN \
             UPDATE {t} SET sync_uid = lower(hex(randomblob(16))), sync_at = datetime('now') \
             WHERE rowid = NEW.rowid AND NEW.sync_uid IS NULL; \
             INSERT INTO sync_log (map_id, tbl, uid, op, version) \
             SELECT {new}, '{t}', sync_uid, 'insert', sync_version FROM {t} \
             WHERE rowid = NEW.rowid AND {ACTIF}; \
             END"
        ),
        // Les triggers ne se déclenchent pas eux-mêmes (recursive_triggers est désactivé par défaut dans SQLite) :
        // l'UPDATE de sync_version ne boucle pas.
        format!(
            "CREATE TRIGGER sync_{t}_upd AFTER UPDATE ON {t} \
             WHEN OLD.sync_uid IS NOT NULL AND {ACTIF} BEGIN \
             UPDATE {t} SET sync_version = OLD.sync_version + 1, sync_at = datetime('now') \
             WHERE rowid = NEW.rowid; \
             INSERT INTO sync_log (map_id, tbl, uid, op, version) \
             VALUES ({new}, '{t}', NEW.sync_uid, 'update', OLD.sync_version + 1); \
             END"
        ),
        format!(
            "CREATE TRIGGER sync_{t}_del AFTER DELETE ON {t} \
             WHEN OLD.sync_uid IS NOT NULL AND {ACTIF} BEGIN \
             INSERT INTO sync_log (map_id, tbl, uid, op, version) \
             VALUES ({old}, '{t}', OLD.sync_uid, 'delete', OLD.sync_version + 1); \
             END"
        ),
    ]
}

/// Crée (ou recrée) les triggers de synchronisation. Appelé après les migrations, à chaque démarrage.
pub async fn installer(db: &sqlx::SqlitePool) -> Result<(), sqlx::Error> {
    let mut tx = db.begin().await?;
    for (t, map) in TABLES {
        for op in ["ins", "upd", "del"] {
            sqlx::query(crate::sql!("DROP TRIGGER IF EXISTS sync_{t}_{op}"))
                .execute(&mut *tx)
                .await?;
        }
        for sql in triggers(t, map) {
            sqlx::query(crate::sql!("{sql}")).execute(&mut *tx).await?;
        }
    }
    tx.commit().await
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Chaque table de la liste a bien les colonnes de la migration 0098.
    #[tokio::test]
    async fn tables_avec_colonnes() {
        let st = crate::test_state().await;
        for (t, _) in TABLES {
            let cols: Vec<String> =
                sqlx::query_scalar(crate::sql!("SELECT name FROM pragma_table_info('{t}')"))
                    .fetch_all(&st.db)
                    .await
                    .unwrap();
            for c in ["sync_uid", "sync_version", "sync_at"] {
                assert!(cols.iter().any(|x| x == c), "{t}.{c}");
            }
        }
    }

    async fn journal(st: &crate::AppState) -> Vec<(Option<i64>, String, String, i64)> {
        sqlx::query_as("SELECT map_id, tbl, op, version FROM sync_log ORDER BY seq")
            .fetch_all(&st.db)
            .await
            .unwrap()
    }

    /// En pause (changements reçus de l'autre base), rien n'est noté et la version reçue est gardée.
    #[tokio::test]
    async fn pause_pendant_l_application() {
        let st = crate::test_state().await;
        let sid: i64 = sqlx::query_scalar("INSERT INTO studios (name) VALUES ('S') RETURNING id")
            .fetch_one(&st.db)
            .await
            .unwrap();
        let mid: i64 =
            sqlx::query_scalar("INSERT INTO maps (studio_id, name) VALUES (?, 'M') RETURNING id")
                .bind(sid)
                .fetch_one(&st.db)
                .await
                .unwrap();
        let mut tx = st.db.begin().await.unwrap();
        sqlx::query("UPDATE sync_pause SET pause = 1")
            .execute(&mut *tx)
            .await
            .unwrap();
        sqlx::query("INSERT INTO milestones (map_id, title, date, sync_uid, sync_version) VALUES (?, 'Bêta', '2027-01-10', 'abc', 7)")
            .bind(mid)
            .execute(&mut *tx)
            .await
            .unwrap();
        sqlx::query(
            "UPDATE milestones SET title = 'Bêta ouverte', sync_version = 8 WHERE sync_uid = 'abc'",
        )
        .execute(&mut *tx)
        .await
        .unwrap();
        sqlx::query("UPDATE sync_pause SET pause = 0")
            .execute(&mut *tx)
            .await
            .unwrap();
        tx.commit().await.unwrap();
        assert!(journal(&st).await.is_empty());
        let v: i64 =
            sqlx::query_scalar("SELECT sync_version FROM milestones WHERE sync_uid = 'abc'")
                .fetch_one(&st.db)
                .await
                .unwrap();
        assert_eq!(v, 8);
        // Hors pause, la modification suivante est notée normalement.
        sqlx::query("UPDATE milestones SET title = 'Sortie' WHERE sync_uid = 'abc'")
            .execute(&st.db)
            .await
            .unwrap();
        assert_eq!(
            journal(&st).await,
            vec![(Some(mid), "milestones".into(), "update".into(), 9)]
        );
    }
}
