//! Home-abbreviated path display so the UI never shows a raw username (X12).
//!
//! Desktop backends persist under the platform data directory:
//! `~/Library/Application Support/...` on macOS, `%APPDATA%\\...` or
//! `%LOCALAPPDATA%\\...` on Windows, and `~/.local/share/...` (or `$HOME`)
//! on Linux. Call [`abbreviate_user_path`] whenever a path is shown to the
//! user (status lines, load/save messages, export confirmations).

use std::ffi::OsString;
use std::path::{Path, PathBuf};

/// Renders `path` with the longest matching home or app-data root replaced
/// by `~` or a `%APPDATA%`-style variable.
fn host_env_lookup(
    key: &str,
    lookup: impl FnOnce(&str) -> Option<std::ffi::OsString>,
) -> Option<std::ffi::OsString> {
    #[cfg(not(target_os = "windows"))]
    if matches!(
        key,
        "TEMP" | "TMP" | "APPDATA" | "LOCALAPPDATA" | "USERPROFILE"
    ) {
        return None;
    }
    lookup(key)
}

pub fn abbreviate_user_path(path: &Path) -> String {
    abbreviate_user_path_with(path, |key| host_env_lookup(key, |k| std::env::var_os(k)))
}

/// Testable form of [`abbreviate_user_path`]: `env` supplies the same
/// variables the process environment would (`HOME`, `USERPROFILE`,
/// `APPDATA`, `LOCALAPPDATA`, `TEMP`, `TMP`, `TMPDIR`, `XDG_DATA_HOME`,
/// `XDG_CONFIG_HOME`).
///
/// Unix `TMPDIR` is abbreviated to `$TMPDIR` only when the configured root is
/// longer than `"$TMPDIR"` itself (so short `/tmp` stays `/tmp/...`, while
/// long macOS per-user `/var/folders/.../T` paths shorten cleanly without
/// using Windows `%TEMP%` syntax; B-1727).
pub fn abbreviate_user_path_with<F>(path: &Path, mut env: F) -> String
where
    F: FnMut(&str) -> Option<OsString>,
{
    let mut best: Option<(usize, String)> = None;
    // Longest root wins, so `%TEMP%` beats `%LOCALAPPDATA%\\Temp` and
    // `%APPDATA%` beats `%USERPROFILE%\\AppData\\Roaming`.
    const MAP: &[(&str, &str, char)] = &[
        ("TEMP", "%TEMP%", '\\'),
        ("TMP", "%TEMP%", '\\'),
        ("TMPDIR", "$TMPDIR", '/'),
        ("APPDATA", "%APPDATA%", '\\'),
        ("LOCALAPPDATA", "%LOCALAPPDATA%", '\\'),
        ("USERPROFILE", "%USERPROFILE%", '\\'),
        ("HOME", "~", '/'),
        ("XDG_DATA_HOME", "~/.local/share", '/'),
        ("XDG_CONFIG_HOME", "~/.config", '/'),
    ];
    for (var, prefix, sep) in MAP {
        let Some(root) = env(var) else {
            continue;
        };
        if root.is_empty() {
            continue;
        }
        if *var == "TMPDIR" && normalize_path_text(&root.to_string_lossy()).len() <= prefix.len() {
            continue;
        }
        let root = PathBuf::from(root);
        if let Some(rest) = strip_prefix_os(path, &root) {
            let rendered = if rest.as_os_str().is_empty() {
                (*prefix).to_string()
            } else {
                format!(
                    "{prefix}{sep}{}",
                    rest.to_string_lossy()
                        .replace('\\', &sep.to_string())
                        .replace('/', &sep.to_string())
                )
            };
            let score = root.to_string_lossy().len();
            if best
                .as_ref()
                .is_none_or(|(best_score, _)| score > *best_score)
            {
                best = Some((score, rendered));
            }
        }
    }
    best.map(|(_, rendered)| rendered)
        .unwrap_or_else(|| path.display().to_string())
}

/// Prefix strip that also accepts Windows paths (and mixed slashes) when
/// this helper is tested on Unix.
fn strip_prefix_os(path: &Path, root: &Path) -> Option<PathBuf> {
    if let Ok(rest) = path.strip_prefix(root) {
        return Some(rest.to_path_buf());
    }
    let path_s = normalize_path_text(&path.to_string_lossy());
    let root_s = normalize_path_text(&root.to_string_lossy());
    if root_s.is_empty() {
        return None;
    }
    let (path_cmp, root_cmp) =
        if looks_like_windows_path(&root_s) || looks_like_windows_path(&path_s) {
            (path_s.to_ascii_lowercase(), root_s.to_ascii_lowercase())
        } else {
            (path_s.clone(), root_s.clone())
        };
    if path_cmp == root_cmp {
        return Some(PathBuf::new());
    }
    let prefix = format!("{root_cmp}/");
    path_cmp.strip_prefix(&prefix).map(|_| {
        let rest = &path_s[prefix.len()..];
        PathBuf::from(rest.replace('/', std::path::MAIN_SEPARATOR_STR))
    })
}

fn normalize_path_text(text: &str) -> String {
    text.replace('\\', "/").trim_end_matches('/').to_string()
}

fn looks_like_windows_path(text: &str) -> bool {
    let bytes = text.as_bytes();
    bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':'
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn abbreviate(path: &str, env: &[(&str, &str)]) -> String {
        let map: HashMap<String, OsString> = env
            .iter()
            .map(|(k, v)| ((*k).to_string(), OsString::from(*v)))
            .collect();
        abbreviate_user_path_with(Path::new(path), |key| map.get(key).cloned())
    }

    #[test]
    fn macos_home_becomes_a_tilde() {
        assert_eq!(
            abbreviate(
                "/Users/chris/Library/Application Support/native-gui/preferences.json",
                &[("HOME", "/Users/chris")],
            ),
            "~/Library/Application Support/native-gui/preferences.json"
        );
    }

    #[test]
    fn linux_home_becomes_a_tilde() {
        assert_eq!(
            abbreviate(
                "/home/chris/.local/share/native-gui/preferences.json",
                &[("HOME", "/home/chris")],
            ),
            "~/.local/share/native-gui/preferences.json"
        );
    }

    #[test]
    fn linux_xdg_data_home_reads_as_local_share() {
        assert_eq!(
            abbreviate(
                "/tmp/native-gui-linux-capture.Nj8CLLpu/data/native-gui/preferences.json",
                &[
                    ("HOME", "/tmp/native-gui-linux-capture.Nj8CLLpu/home"),
                    (
                        "XDG_DATA_HOME",
                        "/tmp/native-gui-linux-capture.Nj8CLLpu/data"
                    ),
                    ("TMPDIR", "/tmp"),
                ],
            ),
            "~/.local/share/native-gui/preferences.json"
        );
    }

    #[test]
    fn windows_appdata_uses_the_environment_variable() {
        assert_eq!(
            abbreviate(
                r"C:\Users\chris\AppData\Roaming\native-gui\preferences.json",
                &[
                    ("APPDATA", r"C:\Users\chris\AppData\Roaming"),
                    ("USERPROFILE", r"C:\Users\chris"),
                ],
            ),
            r"%APPDATA%\native-gui\preferences.json"
        );
    }

    #[test]
    fn non_windows_host_lookup_ignores_leaked_windows_env_vars_b1756() {
        let env = |key: &str| -> Option<std::ffi::OsString> {
            match key {
                "USERPROFILE" => Some("/Users/chris".into()),
                "APPDATA" => Some("/Users/chris/AppData".into()),
                "LOCALAPPDATA" => Some("/Users/chris/LocalAppData".into()),
                "TEMP" | "TMP" => Some("/Users/chris/Temp".into()),
                "HOME" => Some("/Users/chris".into()),
                _ => None,
            }
        };
        let mac_prefs =
            Path::new("/Users/chris/Library/Application Support/native-gui/preferences.json");
        let got = abbreviate_user_path_with(mac_prefs, |k| host_env_lookup(k, env));
        #[cfg(target_os = "windows")]
        assert_eq!(
            got,
            r"%USERPROFILE%\Library\Application Support\native-gui\preferences.json"
        );
        #[cfg(not(target_os = "windows"))]
        assert_eq!(
            got,
            "~/Library/Application Support/native-gui/preferences.json"
        );
    }

    #[test]
    fn windows_temp_wins_over_localappdata() {
        assert_eq!(
            abbreviate(
                r"C:\Users\cbert\AppData\Local\Temp\native-gui-sqlite-explorer-1.csv",
                &[
                    ("TEMP", r"C:\Users\cbert\AppData\Local\Temp"),
                    ("LOCALAPPDATA", r"C:\Users\cbert\AppData\Local"),
                    ("USERPROFILE", r"C:\Users\cbert"),
                ],
            ),
            r"%TEMP%\native-gui-sqlite-explorer-1.csv"
        );
    }

    #[test]
    fn paths_outside_home_are_unchanged() {
        assert_eq!(
            abbreviate(
                "/tmp/sample-home/preferences.json",
                &[("HOME", "/Users/chris")]
            ),
            "/tmp/sample-home/preferences.json"
        );
        assert_eq!(
            abbreviate(
                "/local-storage/native-gui/preferences.json",
                &[("HOME", "/home/demo")]
            ),
            "/local-storage/native-gui/preferences.json"
        );
    }

    #[test]
    fn macos_long_tmpdir_abbreviates_to_dollar_tmpdir_while_short_tmp_stays_literal() {
        assert_eq!(
            abbreviate(
                "/var/folders/r8/hz64hn_s24nd34cb9qsp0_p80000gp/T/native-gui-sqlite-explorer-89621-1.csv",
                &[
                    ("HOME", "/Users/chris"),
                    ("TMPDIR", "/var/folders/r8/hz64hn_s24nd34cb9qsp0_p80000gp/T/"),
                ],
            ),
            "$TMPDIR/native-gui-sqlite-explorer-89621-1.csv"
        );
        assert_eq!(
            abbreviate(
                "/tmp/native-gui-sqlite-explorer-89621-1.csv",
                &[("HOME", "/Users/chris"), ("TMPDIR", "/tmp")],
            ),
            "/tmp/native-gui-sqlite-explorer-89621-1.csv"
        );
    }

    #[test]
    fn a_path_that_is_exactly_home_is_just_a_tilde() {
        assert_eq!(abbreviate("/Users/chris", &[("HOME", "/Users/chris")]), "~");
    }
}
