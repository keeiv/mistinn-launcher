//! When the game goes wrong: finding the crash report it left, and packing everything a developer
//! needs into one zip the player can send. The zip holds the launcher's notes about the computer
//! and the game, the last game's output, its log and its crash report; tokens and the player's
//! home folder are taken out of every file first.

use crate::paths;
use anyhow::Result;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// The largest log file put in a report: the end of a longer one is kept.
const MAX_LOG_BYTES: usize = 4 * 1024 * 1024;

/// Whether a file name ends with the extension, in any case.
fn has_extension(name: &str, extension: &str) -> bool {
    Path::new(name).extension().is_some_and(|e| e.eq_ignore_ascii_case(extension))
}

/// The newest file in `dir` whose name passes `wanted`, changed at or after `since`.
fn newest_in(dir: &Path, since: SystemTime, wanted: impl Fn(&str) -> bool) -> Option<(SystemTime, PathBuf)> {
    std::fs::read_dir(dir)
        .ok()?
        .flatten()
        .filter(|e| e.file_name().to_str().is_some_and(&wanted))
        .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path())))
        .filter(|(time, _)| *time >= since)
        .max_by_key(|(time, _)| *time)
}

/// The crash report the game wrote at or after `since`: Minecraft's own in `crash-reports`, or the
/// Java runtime's `hs_err_pid*.log` when Java itself went down.
pub fn crash_since(game_dir: &Path, since: SystemTime) -> Option<PathBuf> {
    let game = newest_in(&game_dir.join("crash-reports"), since, |n| {
        n.starts_with("crash-") && has_extension(n, "txt")
    });
    let java = newest_in(game_dir, since, |n| n.starts_with("hs_err_pid") && has_extension(n, "log"));
    game.into_iter().chain(java).max_by_key(|(time, _)| *time).map(|(_, path)| path)
}

/// Whether a byte can be part of a token: letters, digits and `-_.`, as in a JWT.
fn token_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.')
}

/// Text with anything shaped like an access token taken out, whoever's it was: the value after
/// `--accessToken`, and every JWT (`eyJ…` with two dots). Old logs may hold a token since replaced,
/// which the saved accounts no longer know.
fn redact_tokens(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = String::with_capacity(text.len());
    let mut at = 0;
    while at < bytes.len() {
        if text[at..].starts_with("--accessToken") {
            let mut end = at + "--accessToken".len();
            while end < bytes.len() && bytes[end] == b' ' {
                end += 1;
            }
            let value = end;
            while end < bytes.len() && !bytes[end].is_ascii_whitespace() {
                end += 1;
            }
            if end > value {
                out.push_str(&text[at..value]);
                out.push_str("[removed]");
                at = end;
                continue;
            }
        }
        if text[at..].starts_with("eyJ") && (at == 0 || !token_byte(bytes[at - 1])) {
            let mut end = at;
            while end < bytes.len() && token_byte(bytes[end]) {
                end += 1;
            }
            if text[at..end].matches('.').count() >= 2 {
                out.push_str("[removed]");
                at = end;
                continue;
            }
        }
        let next = text[at..].chars().next().map_or(1, char::len_utf8);
        out.push_str(&text[at..at + next]);
        at += next;
    }
    out
}

/// Text with every secret, anything shaped like a token, and the player's home folder taken out.
pub fn redact(text: &str, secrets: &[String]) -> String {
    let mut out = text.to_string();
    for secret in secrets.iter().filter(|s| s.len() >= 8) {
        out = out.replace(secret.as_str(), "[removed]");
    }
    out = redact_tokens(&out);
    if let Some(home) = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")) {
        let home = home.to_string_lossy().to_string();
        if home.len() > 3 {
            out = out
                .replace(&home, "%USERPROFILE%")
                .replace(&home.replace('\\', "/"), "%USERPROFILE%");
        }
    }
    out
}

/// A text file's contents for the report: the end of it when it is long.
fn read_tail(path: &Path) -> Option<String> {
    let bytes = std::fs::read(path).ok()?;
    let start = bytes.len().saturating_sub(MAX_LOG_BYTES);
    Some(String::from_utf8_lossy(&bytes[start..]).into_owned())
}

/// Packs a problem report for the instance in `game_dir` and returns where it is. `notes` is the
/// launcher's own description, `output` the last game's output as the launcher saw it.
pub fn export(notes: &str, output: &[String], game_dir: &Path, secrets: &[String]) -> Result<PathBuf> {
    let dir = paths::reports();
    std::fs::create_dir_all(&dir)?;
    let stamp = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let target = dir.join(format!("mistinn-report-{stamp}.zip"));
    let mut zip = zip::ZipWriter::new(std::fs::File::create(&target)?);
    let options = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
    let mut add = |name: &str, text: &str| -> Result<()> {
        zip.start_file(name, options)?;
        zip.write_all(redact(text, secrets).as_bytes())?;
        Ok(())
    };
    add("launcher.txt", notes)?;
    add("game-output.txt", &output.join("\n"))?;
    if let Some(text) = read_tail(&game_dir.join("logs").join("latest.log")) {
        add("latest.log", &text)?;
    }
    if let Some(path) = crash_since(game_dir, UNIX_EPOCH) {
        if let (Some(name), Some(text)) = (path.file_name().and_then(|n| n.to_str()), read_tail(&path)) {
            add(&format!("crash/{name}"), &text)?;
        }
    }
    zip.finish()?;
    Ok(target)
}

/// The jar files in an instance's `mods` folder, by name.
pub fn mod_files(game_dir: &Path) -> Vec<String> {
    let mut out: Vec<String> = std::fs::read_dir(game_dir.join("mods"))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| e.file_name().to_str().map(String::from))
        .filter(|n| has_extension(n, "jar"))
        .collect();
    out.sort();
    out
}

/// Shows a file selected in the file manager, or opens its folder elsewhere.
pub fn reveal(path: &Path) -> std::io::Result<()> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // explorer reads /select, and the path as one argument, the path in quotes
        std::process::Command::new("explorer")
            .raw_arg(format!("/select,\"{}\"", path.display()))
            .spawn()?;
    }
    #[cfg(not(windows))]
    {
        std::process::Command::new("xdg-open").arg(path.parent().unwrap_or(path)).spawn()?;
    }
    Ok(())
}

/// Opens a file with the program the system uses for it.
pub fn open(path: &Path) -> std::io::Result<()> {
    std::process::Command::new(if cfg!(windows) { "explorer" } else { "xdg-open" })
        .arg(path)
        .spawn()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn secrets_are_taken_out() {
        let token = "eyJhbGciOiJIUzI1NiJ9.secret".to_string();
        let out = redact(&format!("--accessToken {token} done"), &[token, "short".into()]);
        assert_eq!(out, "--accessToken [removed] done");
    }

    #[test]
    fn old_tokens_are_taken_out_by_their_shape() {
        assert_eq!(
            redact_tokens("args --accessToken abc123XYZ --uuid 1"),
            "args --accessToken [removed] --uuid 1"
        );
        assert_eq!(redact_tokens("token=eyJhbGc.eyJzdWIi.sig_-x end"), "token=[removed] end");
        // not a token: one dot only, or inside another word
        assert_eq!(redact_tokens("eyJust.text 世界 xeyJa.b.c"), "eyJust.text 世界 xeyJa.b.c");
    }

    #[test]
    fn only_crash_reports_from_this_start_count() {
        let dir = std::env::temp_dir().join(format!("mistinn-crash-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("crash-reports")).unwrap();
        std::fs::write(dir.join("crash-reports").join("crash-old-client.txt"), "old").unwrap();
        let later = SystemTime::now() + std::time::Duration::from_secs(3600);
        assert_eq!(crash_since(&dir, later), None);
        let found = crash_since(&dir, UNIX_EPOCH).unwrap();
        assert!(found.ends_with("crash-old-client.txt"));
        std::fs::write(dir.join("crash-reports").join("notes.txt"), "not a report").unwrap();
        assert!(crash_since(&dir, UNIX_EPOCH).unwrap().ends_with("crash-old-client.txt"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
