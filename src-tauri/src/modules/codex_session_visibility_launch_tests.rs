#[test]
fn only_pre_mutation_process_snapshot_failures_can_be_deferred() {
    assert!(can_defer_launch_snapshot_error("CODEX_SESSION_VISIBILITY_PROCESS_UNAVAILABLE"));
    assert!(can_defer_launch_snapshot_error("CODEX_SESSION_VISIBILITY_TIMEOUT: stage=process_snapshot"));
    for error in [
        "CODEX_SESSION_VISIBILITY_TIMEOUT: stage=sqlite",
        "CODEX_SESSION_VISIBILITY_TIMEOUT: stage=rollout_write",
        "CODEX_SESSION_VISIBILITY_ROLLBACK_FAILED: CODEX_SESSION_VISIBILITY_PROCESS_UNAVAILABLE",
        "CODEX_SESSION_VISIBILITY_ROLLBACK_FAILED: CODEX_SESSION_VISIBILITY_TIMEOUT: stage=process_snapshot",
        "CODEX_DESKTOP_STATE_PREPARATION_FAILED: CODEX_SESSION_VISIBILITY_PROCESS_UNAVAILABLE",
        "CODEX_DESKTOP_STATE_PREPARATION_FAILED: CODEX_SESSION_VISIBILITY_TIMEOUT: stage=process_snapshot",
        "database is locked",
    ] {
        assert!(!can_defer_launch_snapshot_error(error), "{error}");
    }
}

struct VisibilityMtimeFixture {
    dir: tempfile::TempDir,
    rollout: PathBuf,
    original: Vec<u8>,
    original_time: SystemTime,
    target_time: SystemTime,
}

impl VisibilityMtimeFixture {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let content = concat!(
            "{ \"type\":\"session_meta\",\"payload\":{\"id\":\"mtime-thread\",\"model_provider\":\"old\"}}\r\n",
            "{\"type\":\"response_item\",\"payload\":{\"type\":\"message\",\"id\":\"raw-cursor\",\"content\":\"中文🙂\"}}\r\n"
        );
        let relative = "sessions/2026/10/11/rollout-01-mtime.jsonl";
        let rollout = dir.path().join(relative);
        fs::create_dir_all(rollout.parent().unwrap()).unwrap();
        fs::write(&rollout, content).unwrap();
        fs::write(dir.path().join(CONFIG_FILE_NAME), "model_provider = \"relay\"\n").unwrap();
        fs::File::open(&rollout)
            .unwrap()
            .set_modified(UNIX_EPOCH + Duration::new(1_700_000_000, 123_456_789))
            .unwrap();
        let original_time = fs::metadata(&rollout).unwrap().modified().unwrap();
        let target_time = UNIX_EPOCH + Duration::from_millis(1_780_362_123_234);
        let db = Connection::open(dir.path().join(STATE_DB_FILE)).unwrap();
        db.execute_batch(
            "CREATE TABLE threads (
                id TEXT PRIMARY KEY, rollout_path TEXT, model_provider TEXT, has_user_event INTEGER,
                first_user_message TEXT, thread_source TEXT, updated_at INTEGER, updated_at_ms INTEGER
            )",
        ).unwrap();
        db.execute(
            "INSERT INTO threads VALUES ('mtime-thread', ?1, 'openai', 0, 'hello', '', 1780362123, 1780362123234)",
            [relative],
        ).unwrap();
        Self {
            dir,
            rollout,
            original: content.as_bytes().to_vec(),
            original_time,
            target_time,
        }
    }

    fn summary(
        &self,
        reporter: ProgressReporter<'_>,
    ) -> Result<CodexSessionVisibilityRepairSummary, String> {
        repair_session_visibility_for_instances_with_options(
            CodexSessionVisibilityRepairOptions::for_auto_repair_mode(
                CodexSessionVisibilityAutoRepairMode::Current,
            ),
            None,
            reporter,
            RepairTargetSelection::default(),
            vec![CodexSyncInstance {
                id: "mtime-fixture".into(),
                name: "Mtime fixture".into(),
                data_dir: self.dir.path().to_owned(),
                last_pid: None,
            }],
            false,
        )
    }

    fn time(&self) -> SystemTime {
        fs::metadata(&self.rollout).unwrap().modified().unwrap()
    }

    fn assert_hash(&self, expected: &[u8]) {
        use sha2::{Digest, Sha256};
        assert_eq!(
            Sha256::digest(fs::read(&self.rollout).unwrap()),
            Sha256::digest(expected)
        );
    }
}
