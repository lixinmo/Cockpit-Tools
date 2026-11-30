#[path = "../harness_source_items.rs"]
mod harness_source_items;
use harness_source_items::source_items;
use std::{env, fs, path::Path};

fn main() {
    println!("cargo:rustc-check-cfg=cfg(cockpit_project_recovery_harness)");
    println!("cargo:rustc-cfg=cockpit_project_recovery_harness");
    let manifest = env::var_os("CARGO_MANIFEST_DIR").expect("manifest directory");
    let root = Path::new(&manifest).join("../..");
    let out = env::var_os("OUT_DIR").expect("build output directory");
    let out = Path::new(&out);
    let mut helpers = source_items(&root,
        "src-tauri/src/modules/codex_session_visibility_repair_api.rs",
        &["STATE_DB_FILE", "SQLITE_DIR_NAME", "PREFERRED_SQLITE_DB_FILE", "can_defer_launch_snapshot_error"]);
    helpers.push_str(&source_items(&root,
        "src-tauri/src/modules/codex_session_visibility_projects.rs",
        &["QUICK_PROJECT_REPAIR_BUDGET"]));
    helpers.push_str(&source_items(&root,
        "src-tauri/src/modules/codex_session_visibility_catalog.rs",
        &["to_desktop_workspace_path", "is_windows_workspace_path", "trim_safe_windows_trailing_separators"]));
    helpers.push_str(&source_items(&root,
        "src-tauri/src/modules/codex_session_visibility_sqlite_repair.rs",
        &["table_columns"]));
    helpers.push_str(&source_items(&root,
        "src-tauri/src/modules/codex_session_visibility_backup.rs",
        &["sqlite_candidate_paths", "sqlite_dir_session_dbs", "is_sqlite_candidate", "has_codex_session_table"]));
    fs::write(out.join("visibility_helpers.rs"), helpers).expect("write source-derived helpers");

    let windows = source_items(&root,
        "src-tauri/src/modules/windows_operation.rs",
        &["WINDOWS_OPERATION_ERROR_PREFIX", "WindowsOperationErrorPayload", "is_access_denied_message", "format_error", "format_permission_io_error"]);
    fs::write(out.join("windows_errors.rs"), windows).expect("write source-derived error formatting");

    let mut budget_tests = source_items(&root,
        "src-tauri/src/modules/codex_session_visibility_launch_budget_tests.rs",
        &["launch_budget_interrupts_sql_and_rolls_back_its_transaction",
          "expired_launch_budget_is_paused_for_existing_and_fresh_rollback_connections",
          "launch_budget_does_not_detach_a_slow_read_or_leave_deadlines_on_next_worker"]);
    budget_tests.push_str(&source_items(&root,
        "src-tauri/src/modules/codex_session_visibility_launch_tests.rs",
        &["only_pre_mutation_process_snapshot_failures_can_be_deferred"]));
    fs::write(out.join("launch_budget_tests.rs"), budget_tests).expect("write source-derived deadline tests");
}
