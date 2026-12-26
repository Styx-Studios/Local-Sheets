//! The crate's integration tests, one module per file, built as one test binary.
mod cli;
mod control_token;
mod mold;
mod text_to_columns_quotes;

/// The command line, with nothing of the person's in its environment: every folder it may ask for is
/// inside `target/`, and a control token they set is not there.
fn isolated() -> std::process::Command {
    let mut command = std::process::Command::new(env!("CARGO_BIN_EXE_localsheets-cli"));
    for name in ["HOME", "USERPROFILE", "APPDATA", "LOCALAPPDATA", "XDG_RUNTIME_DIR", "XDG_CONFIG_HOME", "XDG_DATA_HOME", "XDG_CACHE_HOME"] {
        command.env(name, env!("CARGO_TARGET_TMPDIR"));
    }
    command.env_remove("LOCALSHEETS_CONTROL_TOKEN").env_remove("LOCALSHEETS_CONTROL_PORT");
    command
}
