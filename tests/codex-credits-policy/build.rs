#[path = "../harness_source_items.rs"]
mod harness_source_items;
use harness_source_items::source_items;
use std::{env, fs, path::PathBuf};

fn main() {
    let root = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").unwrap()).join("../..");
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let parsers = source_items(&root, "src-tauri/src/modules/config.rs",
        &["deserialize_enum_or_default", "parse_persisted_enum"]);
    fs::write(out.join("config_parsers.rs"), parsers).unwrap();
    let speed = source_items(&root, "src-tauri/src/models/codex.rs", &["CodexAppSpeed"]);
    fs::write(out.join("codex_speed.rs"), speed).unwrap();
}
