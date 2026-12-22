//! Finds the optional `yoibi.pak` of extra assets. The sounds and the ships read it apart.
//!
//! The pak is not part of this repository or of public builds. Without it, or with a broken one,
//! the game synthesizes and builds everything as it always has.

/// The file's place beside the program, as for the songs. The browser fetches the same path.
pub const FILE: &str = "assets/yoibi.pak";

/// Reads the pak from `YOIBI_EXTRA_PAK`, beside the program, or in the folder it was started in.
#[cfg(not(target_arch = "wasm32"))]
pub fn read() -> Result<Vec<u8>, String> {
    use std::path::{Path, PathBuf};
    let chosen = std::env::var_os("YOIBI_EXTRA_PAK").map(PathBuf::from);
    let installed = std::env::current_exe()
        .ok()
        .and_then(|program| Some(program.parent()?.join(FILE)));
    let path = chosen
        .into_iter()
        .chain(installed)
        .chain([Path::new(FILE).to_path_buf()])
        .find(|path| path.is_file())
        .ok_or("no pak")?;
    std::fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))
}
