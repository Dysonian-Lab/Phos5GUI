// Prevents additional console window on Windows in release, DO NOT REMOVE!!
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    // The PM3 client sits next to the executable in a read-only install
    // (Nix: the .app's Contents/MacOS). Started from Finder or Spotlight the
    // process has no PATH to it, and device detection spawns `proxmark3` by
    // name, so put the executable's directory first on PATH.
    #[cfg(not(target_os = "windows"))]
    if let Some(dir) = std::env::current_exe().ok().and_then(|e| e.parent().map(|p| p.to_path_buf())) {
        let mut paths = vec![dir];
        if let Some(old) = std::env::var_os("PATH") {
            paths.extend(std::env::split_paths(&old));
        }
        if let Ok(joined) = std::env::join_paths(paths) {
            std::env::set_var("PATH", joined);
        }
    }
    phosphor_lib::run()
}
