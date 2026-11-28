//! Read the Desktop setting store used by the native SSH connections.
use super::codex_session_visibility::{
    check_launch_visibility_budget, configure_launch_visibility_connection_with_busy_limit,
};
use super::ssh_server_identity as identity;
use rusqlite::{Connection, ErrorCode, OpenFlags, TransactionBehavior};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use sha2::{Digest, Sha256};
use std::{fs, path::Path, time::Duration};

const DATABASE: &str = ".codex-global-state.sqlite";
pub(super) const BUSY: &str = "profile_state_busy";
const UNAVAILABLE: &str = "profile_state_unavailable";
const INVALID: &str = "profile_state_invalid";
const UNSUPPORTED: &str = "profile_state_unsupported";

type StateResult<T> = Result<T, &'static str>;

fn sqlite_error(error: rusqlite::Error) -> &'static str {
    match error.sqlite_error_code() {
        Some(ErrorCode::DatabaseBusy | ErrorCode::DatabaseLocked) => BUSY,
        Some(ErrorCode::CannotOpen | ErrorCode::PermissionDenied | ErrorCode::SystemIoFailure) => {
            UNAVAILABLE
        }
        _ => INVALID,
    }
}

fn open_sqlite(profile: &Path, flags: OpenFlags) -> StateResult<Option<Connection>> {
    let path = profile.join(DATABASE);
    if !path.try_exists().map_err(|_| UNAVAILABLE)? {
        return Ok(None);
    }
    let db = Connection::open_with_flags(path, flags).map_err(sqlite_error)?;
    let busy_limit = Duration::from_millis(150);
    db.busy_timeout(busy_limit).map_err(sqlite_error)?;
    configure_launch_visibility_connection_with_busy_limit(&db, busy_limit).map_err(|_| BUSY)?;
    let version: u32 = db
        .pragma_query_value(None, "user_version", |row| row.get(0))
        .map_err(sqlite_error)?;
    match version {
        1 => Ok(Some(db)),
        // The Desktop may have created the file before committing its migration.
        0 => Err(BUSY),
        _ => Err(UNSUPPORTED),
    }
}

fn read_sqlite_state(db: &Connection, include: impl Fn(&str) -> bool) -> StateResult<Value> {
    let mut statement = db
        .prepare("SELECT key, value FROM settings WHERE scope = 'global' ORDER BY key")
        .map_err(sqlite_error)?;
    let mut rows = statement.query([]).map_err(sqlite_error)?;
    let mut snapshot = Map::new();
    while let Some(row) = rows.next().map_err(sqlite_error)? {
        let key: String = row.get(0).map_err(sqlite_error)?;
        check_launch_visibility_budget("read_desktop_settings").map_err(|_| BUSY)?;
        if !include(&key) {
            continue;
        }
        let raw: String = row.get(1).map_err(sqlite_error)?;
        let value: Value = serde_json::from_str(&raw).map_err(|_| INVALID)?;
        snapshot.insert(key, value);
    }
    Ok(Value::Object(snapshot))
}

pub(super) fn load(profile: &Path) -> StateResult<Value> {
    // After migration the JSON file can still exist, but Desktop writes its SQLite store.
    if let Some(mut db) = open_sqlite(profile, OpenFlags::SQLITE_OPEN_READ_ONLY)? {
        let snapshot = db.transaction().map_err(sqlite_error)?;
        return read_sqlite_state(&snapshot, |_| true);
    }
    let raw = fs::read(profile.join(".codex-global-state.json")).map_err(|_| UNAVAILABLE)?;
    serde_json::from_slice(&raw).map_err(|_| INVALID)
}

/// Called under the launch lease after the Desktop instance has stopped.
pub(super) fn prepare_sqlite_startup(
    profile: &Path,
    next_owner: Option<&str>,
) -> StateResult<Option<(Value, bool)>> {
    let Some(mut db) = open_sqlite(profile, OpenFlags::SQLITE_OPEN_READ_WRITE)? else {
        return Ok(None);
    };
    let next_owner = next_owner.unwrap_or(identity::SIGNED_OUT_OWNER);
    let transaction = db
        .transaction_with_behavior(TransactionBehavior::Immediate)
        .map_err(sqlite_error)?;
    let mut state = read_sqlite_state(&transaction, |_| true)?;
    let mut changed_keys = identity::inherit_scoped_owner_local_state(&mut state, next_owner, profile);
    if identity::inherit_scoped_auto_connect(&mut state, next_owner) {
        changed_keys.push(identity::scoped_auto_connect_key(next_owner));
    }
    for key in &changed_keys {
        transaction
            .execute(
                "INSERT INTO settings (scope, key, value) VALUES ('global', ?1, ?2)
                 ON CONFLICT (scope, key) DO UPDATE SET value = excluded.value",
                (key, state[key].to_string()),
            )
            .map_err(sqlite_error)?;
    }
    check_launch_visibility_budget("commit_ssh_settings").map_err(|_| BUSY)?;
    transaction.commit().map_err(sqlite_error)?;
    Ok(Some((state, !changed_keys.is_empty())))
}

// Fields consulted or updated by the project planner. Other SQLite settings stay in SQLite.
pub(crate) fn project_key(key: &str) -> bool {
    matches!(
        key,
        "local-projects"
            | "project-order"
            | "thread-project-assignments"
            | "thread-project-membership-host-ids"
            | "projectless-thread-ids"
            | "app-server-projects-migration-by-host"
            | "app-server-project-id-by-legacy-project-id-by-host"
    )
}

fn project_input(key: &str) -> bool {
    let subkey = identity::owner_subkey(key);
    key == identity::RENDERER_OWNER
        || project_key(subkey)
        || matches!(
            subkey,
            "remote-projects" | "thread-projectless-output-directories"
                | "app-server-pending-project-deletions-by-host"
        )
}

fn project_write_key(key: &str) -> bool {
    project_key(identity::owner_subkey(key))
}

pub(super) fn load_optional_sqlite_state(profile: &Path) -> Result<Option<Value>, String> {
    let Some(mut db) =
        open_sqlite(profile, OpenFlags::SQLITE_OPEN_READ_ONLY).map_err(str::to_owned)?
    else {
        return Ok(None);
    };
    let snapshot = db.transaction().map_err(|e| e.to_string())?;
    read_sqlite_state(&snapshot, project_input)
        .map(Some)
        .map_err(str::to_owned)
}

#[derive(Debug, Serialize, Deserialize)]
pub(crate) struct ProjectSettingsPatch {
    input_hash: String,
    before: Map<String, Value>,
    after: Map<String, Value>,
}

fn settings_hash(state: &Value) -> String {
    format!("{:x}", Sha256::digest(serde_json::to_vec(state).unwrap()))
}

impl ProjectSettingsPatch {
    pub(crate) fn plan(profile: &Path, sqlite: Value, before: &Value, after: &Value) -> Self {
        let mut updated = sqlite.clone();
        for (key, value) in after.as_object().unwrap() {
            if project_key(key) && before.get(key) != Some(value) {
                updated[key] = value.clone();
            }
        }
        let owner = identity::renderer_owner(&updated)
            .unwrap_or(identity::SIGNED_OUT_OWNER)
            .to_owned();
        identity::inherit_scoped_owner_local_state(&mut updated, &owner, profile);
        let mut patch = Self {
            input_hash: settings_hash(&sqlite),
            before: Map::new(),
            after: Map::new(),
        };
        // Journal the exact writes, including ownership fields derived by Desktop.
        for (key, value) in updated.as_object().unwrap() {
            if project_write_key(key) && sqlite.get(key) != Some(value) {
                if let Some(original) = sqlite.get(key) {
                    patch.before.insert(key.clone(), original.clone());
                }
                patch.after.insert(key.clone(), value.clone());
            }
        }
        patch
    }

    pub(crate) fn changed(&self) -> bool {
        !self.after.is_empty()
    }

    fn write(&self, db: &Connection, current: &Value, undo: bool) -> Result<(), String> {
        for (key, planned) in &self.after {
            if !project_write_key(key) {
                return Err("CODEX_PROJECT_JOURNAL_INVALID".into());
            }
            if undo && current.get(key) != Some(planned) {
                continue;
            }
            let value = if undo {
                self.before.get(key)
            } else {
                Some(planned)
            };
            if let Some(value) = value {
                db.execute(
                    "INSERT INTO settings (scope, key, value) VALUES ('global', ?1, ?2)
                    ON CONFLICT (scope, key) DO UPDATE SET value = excluded.value",
                    (key, value.to_string()),
                )
            } else {
                db.execute(
                    "DELETE FROM settings WHERE scope = 'global' AND key = ?1",
                    [key],
                )
            }
            .map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    pub(crate) fn rollback(&self, profile: &Path) -> Result<(), String> {
        let Some(mut db) =
            open_sqlite(profile, OpenFlags::SQLITE_OPEN_READ_WRITE).map_err(str::to_owned)?
        else {
            return Ok(());
        };
        let tx = db
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|e| e.to_string())?;
        let current = read_sqlite_state(&tx, project_input).map_err(str::to_owned)?;
        self.write(&tx, &current, true)?;
        tx.commit().map_err(|e| e.to_string())
    }
}

// Hold the settings write lock from revalidation through the multi-file commit.
// Dropping the connection before COMMIT discards all pending settings writes.
pub(super) fn stage_project_settings(
    profile: &Path,
    patch: Option<&ProjectSettingsPatch>,
) -> Result<Option<Connection>, String> {
    let db = open_sqlite(profile, OpenFlags::SQLITE_OPEN_READ_WRITE).map_err(str::to_owned)?;
    match (db, patch) {
        (None, None) => Ok(None),
        (Some(db), Some(patch)) => {
            db.execute_batch("BEGIN IMMEDIATE")
                .map_err(|e| e.to_string())?;
            let current = read_sqlite_state(&db, project_input).map_err(str::to_owned)?;
            if settings_hash(&current) != patch.input_hash {
                return Err("CODEX_PROJECT_CHANGED".into());
            }
            patch.write(&db, &current, false)?;
            Ok(Some(db))
        }
        _ => Err("CODEX_PROJECT_CHANGED".into()),
    }
}

#[cfg(test)]
pub(super) fn desktop_settings_fixture(profile: &Path, settings: &[(&str, Value)]) -> Connection {
    let db = Connection::open(profile.join(DATABASE)).unwrap();
    db.execute_batch(
        "CREATE TABLE settings (scope TEXT NOT NULL, key TEXT NOT NULL, value TEXT NOT NULL,
             PRIMARY KEY (scope, key)) WITHOUT ROWID;
         PRAGMA user_version = 1;",
    )
    .unwrap();
    for (key, value) in settings {
        db.execute(
            "INSERT INTO settings VALUES ('global', ?1, ?2)",
            (*key, value.to_string()),
        )
        .unwrap();
    }
    db
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn legacy_json_is_used_only_without_a_sqlite_store() {
        let profile = tempfile::tempdir().unwrap();
        let legacy = json!({identity::RENDERER_OWNER: "old"});
        fs::write(
            profile.path().join(".codex-global-state.json"),
            legacy.to_string(),
        )
        .unwrap();
        assert_eq!(load(profile.path()).unwrap(), legacy);
        let db = desktop_settings_fixture(
            profile.path(),
            &[
                (identity::RENDERER_OWNER, json!("new")),
                (
                    identity::CONNECTIONS,
                    json!([
                        {"hostId":"enabled","alias":"current-host"},
                        {"hostId":"disabled","alias":"disabled-host"}
                    ]),
                ),
                (
                    &identity::scoped_auto_connect_key("new"),
                    json!({"enabled":true,"disabled":false}),
                ),
                (
                    &identity::scoped_auto_connect_key("old"),
                    json!({"disabled":true}),
                ),
            ],
        );
        let active = load(profile.path()).unwrap();
        assert_eq!(identity::renderer_owner(&active), Some("new"));
        assert_eq!(
            identity::aliases(&active),
            [("enabled".into(), "current-host".into())]
        );
        db.pragma_update(None, "user_version", 0).unwrap();
        assert_eq!(load(profile.path()), Err(BUSY));
        db.pragma_update(None, "user_version", 2).unwrap();
        assert_eq!(load(profile.path()), Err(UNSUPPORTED));
    }

    #[test]
    fn a_locked_sqlite_store_never_falls_back_to_stale_json() {
        let profile = tempfile::tempdir().unwrap();
        fs::write(profile.path().join(".codex-global-state.json"), "{}").unwrap();
        let db = desktop_settings_fixture(profile.path(), &[]);
        db.execute_batch("BEGIN EXCLUSIVE").unwrap();
        assert_eq!(load(profile.path()), Err(BUSY));
        db.execute_batch("ROLLBACK").unwrap();
        assert_eq!(load(profile.path()).unwrap(), json!({}));
    }
}
