use super::*;

struct Fixture {
    temp: tempfile::TempDir,
    root: String,
}
impl Fixture {
    fn new() -> Self {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("workspace");
        fs::create_dir(&root).unwrap();
        let f = Self {
            temp,
            root: root.to_string_lossy().into(),
        };
        let db = Connection::open(f.home().join("state_5.sqlite")).unwrap();
        db.execute_batch("CREATE TABLE projects(id TEXT PRIMARY KEY,name TEXT,metadata TEXT);
            CREATE TABLE project_roots(project_id TEXT,path TEXT,position INTEGER);
            CREATE TABLE threads(id TEXT PRIMARY KEY,cwd TEXT,source TEXT,project_id TEXT,has_user_event INTEGER);
            INSERT INTO projects VALUES('server','Project','{}');").unwrap();
        db.execute("INSERT INTO project_roots VALUES('server',?1,0)", [&f.root])
            .unwrap();
        db.execute(
            "INSERT INTO threads VALUES('chat',?1,'cli','server',1)",
            [&f.root],
        )
        .unwrap();
        db.execute(
            "INSERT INTO threads VALUES('child',?1,'subagent','server',1)",
            [&f.root],
        )
        .unwrap();
        f
    }
    fn home(&self) -> &Path {
        self.temp.path()
    }
    fn local(&self, alias: &str) -> Value {
        json!({
            "local-projects": {alias:{"id":alias,"name":"My project","rootPaths":[self.root]}},
            "project-order":[alias],
            MAP: {format!("local:{}",self.home().display()):{alias:"server"}},
            ASSIGN: {"chat":{"projectKind":"local","projectId":alias}},
            HOSTS: {"chat":"local"}
        })
    }
    fn write(&self, state: &Value) {
        fs::write(self.home().join(STATE), serde_json::to_vec(state).unwrap()).unwrap();
    }
    fn state(&self) -> Value {
        serde_json::from_slice(&fs::read(self.home().join(STATE)).unwrap()).unwrap()
    }
}

// Exact relevant native constructor/identity behavior. A top-level-only repair
// fails this sequence because Desktop archives it, clears it, then loads a scope.
fn native_select(state: &mut Value, owner: Option<&str>) {
    let Some(mut scopes) = state.get(SCOPES).cloned() else {
        return;
    };
    if owner.is_some() && scopes["owner"].as_str() == owner {
        return;
    }
    let atoms = object(&state[ATOMS]);
    if let Some(current) = scopes["owner"].as_str().map(str::to_string) {
        scopes["inactive"][&current] = json!({
            "globals":scoped_globals(state),
            "atoms":atoms.iter().filter(|(key,_)| !SHARED_ATOMS.contains(&key.as_str()))
                .map(|(key,value)| (key.clone(),value.clone())).collect::<BTreeMap<_,_>>(),
        });
    }
    let target = owner
        .and_then(|id| scopes["inactive"].get(id))
        .cloned()
        .unwrap_or_else(|| json!({"globals":{},"atoms":{}}));
    for key in SCOPED_GLOBALS {
        state.as_object_mut().unwrap().remove(*key);
        if let Some(value) = target["globals"].get(*key) {
            state[*key] = value.clone();
        }
    }
    let mut next_atoms = object(&target["atoms"]);
    next_atoms.extend(
        atoms
            .into_iter()
            .filter(|(key, _)| SHARED_ATOMS.contains(&key.as_str())),
    );
    state[ATOMS] = json!(next_atoms);
    scopes["owner"] = json!(owner);
    if let Some(owner) = owner {
        scopes["inactive"].as_object_mut().unwrap().remove(owner);
    }
    state[SCOPES] = scopes;
}
fn native_start(mut state: Value, owner: Option<&str>) -> Value {
    native_select(&mut state, None);
    if owner.is_some() {
        native_select(&mut state, owner);
    }
    state
}

#[test]
fn sqlite_ssh_preferences_roll_back_when_the_launch_deadline_expires_during_write() {
    let f = Fixture::new();
    let outgoing = identity::scoped_auto_connect_key("old");
    let incoming = identity::scoped_auto_connect_key("new");
    let db = desktop_state::desktop_settings_fixture(f.home(), &[
        (identity::RENDERER_OWNER, json!("old")),
        (identity::CONNECTIONS, json!([{"hostId":"ssh", "alias":"example"}])),
        (&outgoing, json!({"ssh":true})),
    ]);
    // Keep the settings transaction in progress while its deadline expires.
    db.execute_batch("CREATE TRIGGER slow_insert AFTER INSERT ON settings BEGIN
        SELECT sum(x) FROM (WITH RECURSIVE n(x) AS (VALUES(0) UNION ALL
            SELECT x+1 FROM n WHERE x<2000000) SELECT x FROM n); END;").unwrap();
    let result = super::super::super::with_launch_visibility_budget(
        std::time::Duration::from_millis(50), || prepare(f.home(), Some("new")),
    );
    assert!(result.unwrap_err().contains(LAUNCH_VISIBILITY_TIMEOUT));
    let inherited: bool = db.query_row(
        "SELECT EXISTS(SELECT 1 FROM settings WHERE scope='global' AND key=?1)",
        [&incoming], |row| row.get(0),
    ).unwrap();
    assert!(!inherited);
    assert!(!f.home().join("codex-app/config.json").exists());
}

#[test]
fn account_switch_keeps_verified_projectless_threads_in_the_api_key_sidebar() {
    let f = Fixture::new();
    let db = Connection::open(f.home().join("state_5.sqlite")).unwrap();
    db.execute_batch("ALTER TABLE threads ADD COLUMN first_user_message TEXT;")
        .unwrap();
    for id in ["unassigned", "remote", "cloud", "hidden-child"] {
        let source = if id == "hidden-child" {
            "subagent"
        } else {
            "vscode"
        };
        let cwd = if id == "cloud" {
            "/tmp/.chatgpt-projects/private"
        } else {
            &f.root
        };
        db.execute(
            "INSERT INTO threads VALUES(?1,?2,?3,NULL,0,'fixture user message')",
            (id, cwd, source),
        )
        .unwrap();
    }
    let mut state = f.local("legacy");
    state[SCOPES] = json!({"owner":"a","inactive":{}});
    state["projectless-thread-ids"] = json!([
        "unassigned",
        "remote",
        "cloud",
        "hidden-child",
        "chat",
        "unknown"
    ]);
    state[HOSTS]["remote"] = json!("ssh-host");
    state["thread-projectless-output-directories"] = json!({"unassigned":"/private/source-only"});
    // Exercise the saved-ID lookup used when the full thread scan times out.
    let target = json!({});
    let sources = [&target, &state];
    let ids = presentation::referenced_threads(&sources).unwrap();
    let threads = read_threads_by_ids(&db, &ids).unwrap();
    let view = local_view(f.home(), &sources, &read_projects(&db).unwrap(), &threads).unwrap();
    assert_eq!(view[PROJECTLESS_THREADS], json!(["unassigned"]));
    drop(db);
    f.write(&state);

    prepare(f.home(), None).unwrap();
    let key = native_start(f.state(), None);
    assert_eq!(key["projectless-thread-ids"], json!(["unassigned"]));
    assert!(key.get("thread-projectless-output-directories").is_none());
    assert_eq!(key[ASSIGN]["chat"]["projectId"], "legacy");
    assert_eq!(
        key[PARKED]["inactive"]["a"]["globals"]["projectless-thread-ids"],
        state["projectless-thread-ids"]
    );
    f.write(&key);
    assert!(!prepare(f.home(), None).unwrap());
}

#[test]
fn account_project_switch_restores_large_history_and_state_across_a_b_a() {
    let f = Fixture::new();
    let db = Connection::open(f.home().join("state_5.sqlite")).unwrap();
    db.execute_batch("WITH RECURSIVE n(x) AS (VALUES(1) UNION ALL SELECT x+1 FROM n WHERE x<3500)
        INSERT INTO threads SELECT 'many-'||x,cwd,CASE WHEN x%5=0 THEN 'subagent' ELSE source END,project_id,has_user_event FROM n JOIN threads ON id='chat'").unwrap();
    let before_db: Vec<(String, Option<String>, String, String, i64)> = db
        .prepare("SELECT id,project_id,cwd,source,has_user_event FROM threads ORDER BY id")
        .unwrap()
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?, row.get(4)?)))
        .unwrap().map(Result::unwrap).collect();
    let mut original = f.local("legacy");
    original[SCOPES] = json!({"owner":"a","inactive":{
        "b":{"atoms":{"private-b":true},"globals":{"remote-projects":{"remote-b":{}}}}
    }});
    original[ATOMS] = json!({"private-a":true,"thread-sort-key":"updated"});
    original["remote-projects"] = json!({"remote-a":{}});
    original["large-cache"] = json!("x".repeat(2_000_001));
    f.write(&original);
    let backup = f.home().join(format!("{STATE}.bak"));
    let backup_bytes = serde_json::to_vec(&json!({"previous-cache":"b".repeat(2_000_001)})).unwrap();
    fs::write(&backup, &backup_bytes).unwrap();
    for owner in ["b", "a"] {
        assert!(prepare(f.home(), Some(owner)).unwrap());
        let booted = native_start(f.state(), Some(owner));
        for key in ["local-projects", "project-order", MAP, "large-cache"] {
            assert_eq!(booted[key], original[key], "owner={owner}, key={key}");
        }
        assert_eq!(booted[SCOPES]["owner"], owner);
        assert_eq!(booted[ASSIGN].as_object().unwrap().len(), 2801);
        assert_eq!(booted[ASSIGN]["many-3499"]["projectId"], "legacy");
        assert_eq!(booted[HOSTS]["many-3499"], "local");
        assert!(booted[ASSIGN].get("many-3500").is_none());
        assert!(booted[ASSIGN].get("child").is_none());
        let private = format!("private-{owner}");
        let remote = format!("remote-{owner}");
        assert_eq!(booted[ATOMS][&private], true);
        assert!(booted["remote-projects"].get(&remote).is_some());
        let other = if owner == "a" { "b" } else { "a" };
        assert!(booted[ATOMS].get(format!("private-{other}")).is_none());
        assert!(booted["remote-projects"].get(format!("remote-{other}")).is_none());
        assert_eq!(fs::read(&backup).unwrap(), backup_bytes);
        f.write(&booted);
        assert!(!prepare(f.home(), Some(owner)).unwrap(), "repeat launch: {owner}");
    }
    let after_db: Vec<(String, Option<String>, String, String, i64)> = db
        .prepare("SELECT id,project_id,cwd,source,has_user_event FROM threads ORDER BY id")
        .unwrap()
        .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?, row.get(4)?)))
        .unwrap().map(Result::unwrap).collect();
    assert_eq!(after_db, before_db, "account-state preparation never rewrites history rows");
    assert_eq!(f.state()[ATOMS], original[ATOMS]);
    assert_eq!(f.state()["remote-projects"], original["remote-projects"]);
}

#[test]
fn account_project_switch_respects_launch_deadline_without_writing() {
    let f = Fixture::new();
    f.write(&json!({SCOPES:{"owner":"b","inactive":{
        "a":{"globals":f.local("legacy"),"atoms":{}}
    }}}));
    let before = fs::read(f.home().join(STATE)).unwrap();
    let result =
        super::super::super::with_launch_visibility_budget(std::time::Duration::ZERO, || {
            prepare(f.home(), Some("b"))
        });
    assert!(result
        .unwrap_err()
        .contains("CODEX_SESSION_VISIBILITY_TIMEOUT"));
    assert_eq!(fs::read(f.home().join(STATE)).unwrap(), before);
}

fn state_with_ssh(f: &Fixture) -> Value {
    let mut state = f.local("legacy");
    state[SCOPES] = json!({"owner":"a","inactive":{}});
    state["codex-managed-remote-connections"] = json!([
        {"hostId":"ssh","hostname":"fixture.invalid"}
    ]);
    state["remote-connection-auto-connect-by-host-id"] = json!({"ssh":true});
    state["selected-remote-host-id"] = json!("ssh");
    state["active-remote-project-id"] = json!("bookmark");
    state["remote-projects"] = json!([
        {"id":"bookmark","hostId":"ssh","label":"Before","remotePath":"/before"}
    ]);
    state
}

#[test]
fn slow_history_does_not_block_local_and_ssh_project_restoration() {
    let f = Fixture::new();
    let original = state_with_ssh(&f);
    f.write(&original);
    let db = Connection::open(f.home().join("state_5.sqlite")).unwrap();
    // Synthesize a history whose ordered scan cannot finish within the launch
    // budget, without generating or writing millions of fixture rows.
    db.execute_batch(
        "ALTER TABLE threads RENAME TO fixture_threads;
         CREATE VIEW threads AS
         WITH RECURSIVE n(x) AS (VALUES(1) UNION ALL SELECT x+1 FROM n WHERE x<1000000000)
         SELECT id,cwd,source,project_id,has_user_event FROM fixture_threads
         UNION ALL SELECT 'extra-'||x,'unused','cli','server',1 FROM n;",
    )
    .unwrap();
    drop(db);

    with_launch_visibility_budget(std::time::Duration::from_secs(2), || {
        prepare(f.home(), Some("b"))
    })
    .unwrap();
    let booted = native_start(f.state(), Some("b"));
    assert_eq!(booted["local-projects"], original["local-projects"]);
    assert_eq!(booted["remote-projects"], original["remote-projects"]);
    assert!(booted.get(ASSIGN).is_none());
    assert_eq!(
        booted[SCOPES]["inactive"]["a"]["globals"][ASSIGN],
        original[ASSIGN]
    );
}

#[test]
fn modern_owner_switch_shares_local_projects_and_preserves_each_owners_cloud_and_remote_state() {
    let f = Fixture::new();
    let key = identity::scoped_owner_value_key;
    let host = format!("local:{}", f.home().display());
    let db = desktop_state::desktop_settings_fixture(
        f.home(),
        &[
            (identity::RENDERER_OWNER, json!("a")),
            (
                &key("local-projects", "a"),
                json!({"local":{"id":"local"}, "cloud-a":{"chatGptBacking":{"id":"private-a"}}}),
            ),
            (
                &key("local-projects", "b"),
                json!({"cloud-b":{"chatGptBacking":{"id":"private-b"}}}),
            ),
            (
                &key(MAP, "a"),
                json!({&host: {"local":"local","alias-a":"cloud-a"}, "ssh-without-threads":{"alias":"remote-a"}, "local:/other-profile":{"alias":"other"}}),
            ),
            (&key(MAP, "b"), json!({"ssh-b":{"b":"keep"}})),
            (
                &key("sidebar-project-thread-orders", "a"),
                json!({"local":{"threadIds":["chat","r","c"],"label":"cloud-a"}}),
            ),
            (&key("project-order", "a"), json!(["local", "cloud-a"])),
            (&key("project-order", "b"), json!(["cloud-b"])),
            (
                &key(ASSIGN, "a"),
                json!({"r":{"projectKind":"remote","projectId":"remote-a"}, "c":{"projectKind":"chatgpt","projectId":"cloud-a"}}),
            ),
            (&key(HOSTS, "a"), json!({"r":"ssh-a"})),
            (
                &key("thread-writable-roots", "a"),
                json!({"r":["/home/private"], "chat":["/work/local"]}),
            ),
            (&key("selected-project", "a"), json!("cloud-a")),
            (&key("selected-project", "b"), json!("cloud-b")),
        ],
    );
    prepare(f.home(), Some("b")).unwrap();
    let read = |field: &str, account: &str| -> Value {
        let raw: Option<String> = rusqlite::OptionalExtension::optional(db.query_row(
            "SELECT value FROM settings WHERE scope='global' AND key=?1",
            [key(field, account)],
            |row| row.get(0),
        ))
        .unwrap();
        raw.map(|v| serde_json::from_str(&v).unwrap())
            .unwrap_or(Value::Null)
    };
    assert_eq!(
        read("local-projects", "b"),
        json!({"local":{"id":"local"},"cloud-b":{"chatGptBacking":{"id":"private-b"}}})
    );
    assert!(read("local-projects", "a").get("cloud-b").is_none());
    assert_eq!(read("project-order", "b"), json!(["local", "cloud-b"]));
    assert_eq!(
        read(MAP, "b"),
        json!({&host: {"local":"local"}, "ssh-b":{"b":"keep"}})
    );
    assert!(read(MAP, "a").get("ssh-b").is_none());
    assert_eq!(
        read("sidebar-project-thread-orders", "b")["local"],
        json!({"threadIds":["chat"],"label":"cloud-a"})
    );
    assert_eq!(read("selected-project", "b"), json!("cloud-b"));
    assert_eq!(read("selected-project", "a"), json!("cloud-a"));
    assert!(read(ASSIGN, "b").get("c").is_none());
    assert!(read(ASSIGN, "b").get("r").is_none());
    assert!(read(HOSTS, "b").get("r").is_none());
    assert_eq!(
        read("thread-writable-roots", "b"),
        json!({"chat":["/work/local"]})
    );
}
