# Isolated local-project recovery tests

Run from the repository root with the existing Rust toolchain:

```sh
CARGO_TARGET_DIR=target/project-recovery-harness cargo test --locked --release \
  --manifest-path tests/codex-local-project-recovery/Cargo.toml --lib -- --test-threads=1
```

This independent workspace compiles the actual project recovery module and its
existing tests. It also imports the actual launch-budget implementation and
atomic-write implementation and SSH identity helpers, including SQLite interruption, rollback,
compare-and-swap and concurrency protections. `build.rs` selects parent-module
path/SQLite helpers and four existing deadline tests directly from their source
syntax trees; missing source items fail the build. No helper implementation is
re-created here. The only shim is a warning-log sink.

The isolated tests cover the fork's project and account-state protections with
temporary profiles. Two full-App deadline tests also exercise rollback through
the enclosing desktop/session orchestration.

## Optional read-only preview

The ignored preview calls the real `scan_for_repair(home, None, true)` under the
real 500 ms launch budget. Supply the intended Codex data directory explicitly:

```sh
COCKPIT_PROJECT_RECOVERY_READONLY_HOME=/absolute/codex/data \
CARGO_TARGET_DIR=target/project-recovery-harness cargo test --locked --release \
  --manifest-path tests/codex-local-project-recovery/Cargo.toml \
  --lib readonly_preview_current_project_metadata -- --ignored --exact --nocapture
```

It prints only elapsed time, whether a plan would change metadata, and change
counts. It does not call `apply`, `rollback`, `recover_pending` or account-state
`prepare`, does not switch accounts or stop an application, and does not print
project names, paths, account identities or conversation contents. A preview
failure reports a coarse category without printing the underlying data error.
The preview is optional and is not a background repair service.
