use super::*;

struct Fixture {
    temp: tempfile::TempDir,
    root: String,
}

impl Fixture {
    fn new() -> Self {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("Project");
        fs::create_dir(&root).unwrap();
        let f = Self {
            temp,
            root: root.to_string_lossy().into_owned(),
        };
        atomic_value(&f.home().join(STATE), &json!({"unrelated":{"keep":true}})).unwrap();
        let db = f.db();
        db.execute_batch("CREATE TABLE projects(id TEXT PRIMARY KEY,name TEXT,metadata TEXT,created_at_ms INTEGER,updated_at_ms INTEGER);
            CREATE TABLE project_roots(project_id TEXT,path TEXT,position INTEGER);
            CREATE TABLE threads(id TEXT PRIMARY KEY,cwd TEXT,source TEXT,thread_source TEXT,project_id TEXT,has_user_event INTEGER,first_user_message TEXT,archived INTEGER,model_provider TEXT,updated_at INTEGER);
            INSERT INTO projects VALUES('server','Project','{}',10,20);").unwrap();
        db.execute("INSERT INTO project_roots VALUES('server',?1,0)", [&f.root])
            .unwrap();
        for (id, source, kind, archive) in [
            ("chat", "cli", "user", 0),
            ("archived", "vscode", "user", 1),
            ("child", "{\"subagent\":{}}", "user", 0),
            ("guardian", "vscode", "guardian", 0),
        ] {
            db.execute(
                "INSERT INTO threads VALUES(?1,?2,?3,?4,NULL,1,'hello',?5,'original',123)",
                rusqlite::params![id, f.root, source, kind, archive],
            )
            .unwrap();
        }
        f
    }
    fn home(&self) -> &Path {
        self.temp.path()
    }
    fn db(&self) -> Connection {
        Connection::open(self.home().join("state_5.sqlite")).unwrap()
    }
    fn state(&self) -> Value {
        decode(read_bytes(&self.home().join(STATE)).unwrap().as_deref()).unwrap()
    }
    fn set(&self, state: &Value) {
        atomic_value(&self.home().join(STATE), state).unwrap();
    }
    fn scan(&self) -> Plan {
        scan_for_repair(self.home(), None, false).unwrap().unwrap()
    }
    fn apply(&self, plan: &Plan) -> PathBuf {
        let backup = self.home().join(format!("backup-{}", uuid::Uuid::new_v4()));
        apply(plan, &backup).unwrap();
        backup
    }
    fn project(&self, id: &str) -> Option<String> {
        self.db()
            .query_row("SELECT project_id FROM threads WHERE id=?1", [id], |r| {
                r.get(0)
            })
            .unwrap()
    }
    fn catalog(&self) -> PathBuf {
        fs::create_dir_all(self.home().join("sqlite")).unwrap();
        let path = self.home().join("sqlite/codex-dev.db");
        let db = Connection::open(&path).unwrap();
        db.execute_batch("CREATE TABLE local_thread_catalog(host_id TEXT,thread_id TEXT,project_id TEXT,cwd TEXT);
            CREATE TABLE local_thread_catalog_metadata(catalog_revision INTEGER);
            INSERT INTO local_thread_catalog_metadata VALUES(1);").unwrap();
        for host in ["local", "remote"] {
            db.execute(
                "INSERT INTO local_thread_catalog VALUES(?1,'chat',NULL,?2)",
                rusqlite::params![host, self.root],
            )
            .unwrap();
        }
        path
    }
}

#[test]
fn quick_projects_repair_more_than_2048_threads_without_exposing_child_sessions() {
    let f = Fixture::new();
    let catalog = f.catalog();
    f.db().execute_batch("WITH RECURSIVE n(x) AS (VALUES(1) UNION ALL SELECT x+1 FROM n WHERE x<3500)
        INSERT INTO threads SELECT 'many-'||x,cwd,CASE WHEN x%5=0 THEN 'subagent' ELSE source END,thread_source,NULL,has_user_event,first_user_message,archived,model_provider,updated_at FROM n JOIN threads ON id='chat'").unwrap();
    Connection::open(&catalog).unwrap().execute(
        "INSERT INTO local_thread_catalog VALUES('local','many-3499',NULL,?1)", [&f.root],
    ).unwrap();
    let before = f.state();
    let plan = scan_for_repair(f.home(), None, true).unwrap().unwrap();
    assert_eq!(plan.counts.projects, 1);
    assert_eq!(plan.counts.assignments, 2802);
    assert_eq!(plan.counts.thread_rows, 2802);
    assert_eq!(plan.counts.catalog_rows, 2);
    assert_eq!(f.state(), before, "preview does not write");
    f.apply(&plan); // Commit-time root-thread revalidation must be unrestricted too.
    assert_eq!(f.project("many-3499").as_deref(), Some("server"));
    assert!(f.project("many-3500").is_none(), "subagents remain unassigned");
    assert!(f.project("child").is_none());
    assert!(f.project("guardian").is_none());
    let after = f.state();
    assert_eq!(after["local-projects"]["server"]["name"], "Project");
    assert_eq!(after[ASSIGN].as_object().unwrap().len(), 2802);
    assert_eq!(after[HOSTS]["many-3499"], "local");
    assert!(after[ASSIGN].get("many-3500").is_none());
    assert_eq!(Connection::open(catalog).unwrap().query_row(
        "SELECT project_id FROM local_thread_catalog WHERE host_id='local' AND thread_id='many-3499'",
        [], |row| row.get::<_, String>(0),
    ).unwrap(), "server");
    assert!(!scan_for_repair(f.home(), None, true).unwrap().unwrap().changed());
}

#[test]
fn quick_projects_accept_large_state_and_backup_with_precise_backups() {
    for large_file in [STATE.to_string(), format!("{STATE}.bak")] {
        let f = Fixture::new();
        f.catalog();
        let mut large = f.state();
        large["large-cache"] = json!("x".repeat(20_000_001));
        let raw = serde_json::to_vec(&large).unwrap();
        fs::write(f.home().join(&large_file), &raw).unwrap();
        let before = f.state();
        let plan = scan_for_repair(f.home(), None, true).unwrap().unwrap();
        assert_eq!(plan.counts.projects, 1, "{large_file}");
        assert_eq!(plan.counts.assignments, 2, "{large_file}");
        assert_eq!(plan.counts.catalog_rows, 1, "{large_file}");
        assert_eq!(f.state(), before, "preview: {large_file}");
        let backup = f.apply(&plan);
        assert_eq!(fs::read(backup.join(&large_file)).unwrap(), raw);
        assert_eq!(f.state()["large-cache"], before["large-cache"]);
        assert_eq!(f.project("chat").as_deref(), Some("server"));
        assert_eq!(f.state()[ASSIGN]["chat"]["projectId"], "server");
        assert_eq!(f.state()[HOSTS]["chat"], "local");
        assert_eq!(Connection::open(f.home().join("sqlite/codex-dev.db")).unwrap().query_row(
            "SELECT project_id FROM local_thread_catalog WHERE host_id='local'",
            [], |row| row.get::<_, String>(0),
        ).unwrap(), "server");
        assert!(!scan_for_repair(f.home(), None, true).unwrap().unwrap().changed());
    }
}

#[test]
fn local_projects_budget_expires_before_mutation_and_existing_data_stays_available() {
    let f = Fixture::new();
    let before = f.state();
    let result = super::super::with_launch_visibility_budget(std::time::Duration::ZERO, || {
        scan_for_repair(f.home(), None, false)
    });
    assert!(result.unwrap_err().contains("CODEX_SESSION_VISIBILITY_TIMEOUT"));
    assert_eq!(f.state(), before);
    assert!(f.project("chat").is_none());
    f.apply(&f.scan());
    assert!(!f.scan().changed());
}

#[test]
fn sqlite_project_repair_keeps_private_settings_in_their_original_store() {
    let f = Fixture::new();
    let db = crate::modules::ssh_server_desktop_state::desktop_settings_fixture(
        f.home(),
        &[
            ("local-projects", json!({})),
            ("unrelated", json!("sqlite-only-fixture")),
            (
                "electron-owner-atoms:other",
                json!({"private": "sqlite-only-fixture"}),
            ),
        ],
    );
    let plan = f.scan();
    let backup = f.apply(&plan);
    for file in [
        f.home().join(STATE),
        f.home().join(format!("{STATE}.bak")),
        backup.join("project-recovery-plan.json"),
    ] {
        assert!(!fs::read_to_string(file)
            .unwrap()
            .contains("sqlite-only-fixture"));
    }
    assert_eq!(f.state()["unrelated"], json!({"keep":true}));
    assert_eq!(
        db.query_row(
            "SELECT value FROM settings WHERE key='unrelated'",
            [],
            |r| r.get::<_, String>(0)
        )
        .unwrap(),
        "\"sqlite-only-fixture\""
    );
}

#[test]
fn sqlite_project_repair_rejects_a_newer_assignment_before_any_write() {
    let f = Fixture::new();
    let before = f.state();
    let db = crate::modules::ssh_server_desktop_state::desktop_settings_fixture(
        f.home(),
        &[("local-projects", json!({})), (ASSIGN, json!({}))],
    );
    let plan = f.scan();
    let newer = json!({"chat":{"projectKind":"remote","projectId":"newer"}}).to_string();
    db.execute(
        "UPDATE settings SET value=?1 WHERE key=?2",
        (&newer, ASSIGN),
    )
    .unwrap();
    assert!(apply(&plan, &f.home().join("backup"))
        .unwrap_err()
        .contains("CODEX_PROJECT_CHANGED"));
    assert_eq!(
        db.query_row("SELECT value FROM settings WHERE key=?1", [ASSIGN], |r| {
            r.get::<_, String>(0)
        })
        .unwrap(),
        newer
    );
    assert_eq!(f.state(), before);
    assert!(f.project("chat").is_none());
}

#[test]
fn crash_recovery_undoes_owner_scoped_sqlite_changes_and_preserves_newer_settings() {
    let f = Fixture::new();
    let scoped = crate::modules::ssh_server_identity::scoped_owner_value_key(ASSIGN, "a");
    let db = crate::modules::ssh_server_desktop_state::desktop_settings_fixture(
        f.home(),
        &[
            ("electron-renderer-content-owner", json!("a")),
            ("local-projects", json!({})),
            (ASSIGN, json!({})),
            (&scoped, json!({})),
        ],
    );
    let plan = f.scan();
    let backup = f.apply(&plan);
    let setting = |key: &str| -> Value {
        let value: String = db
            .query_row("SELECT value FROM settings WHERE key=?1", [key], |r| {
                r.get(0)
            })
            .unwrap();
        serde_json::from_str(&value).unwrap()
    };
    assert_eq!(setting(&scoped)["chat"]["projectId"], "server");
    let newer = json!({"chat":{"projectKind":"remote","projectId":"newer"}});
    db.execute(
        "UPDATE settings SET value=?1 WHERE key=?2",
        (newer.to_string(), ASSIGN),
    )
    .unwrap();
    atomic_value(&f.home().join(JOURNAL), &backup).unwrap();
    recover_pending(f.home()).unwrap();
    assert_eq!(setting(&scoped), json!({}));
    assert_eq!(setting(ASSIGN), newer);
}

#[test]
fn pending_deletions_in_either_store_protect_projects_without_other_sqlite_settings() {
    let pending = "app-server-pending-project-deletions-by-host";
    let scoped = crate::modules::ssh_server_identity::scoped_owner_value_key(pending, "a");
    for (sqlite_key, sqlite_id, legacy_id) in [
        (pending, "server", None),
        (scoped.as_str(), "server", None),
        (pending, "other", Some("server")),
    ] {
        let f = Fixture::new();
        let mut before = f.state();
        let host = host_key(&before, f.home());
        if let Some(id) = legacy_id {
            before[pending] = json!({&host: {"legacy": {"projectId": id}}});
            f.set(&before);
        }
        let _sqlite = crate::modules::ssh_server_desktop_state::desktop_settings_fixture(
            f.home(),
            &[(
                sqlite_key,
                json!({&host: {"native": {"projectId": sqlite_id}}}),
            )],
        );
        let plan = f.scan();
        assert!(plan.after["local-projects"]["server"].is_null());
        assert!(plan.after[ASSIGN]["chat"].is_null());
        assert_eq!(plan.after.get(pending), before.get(pending));
        assert!(plan.after.get(&scoped).is_none());
    }
}
