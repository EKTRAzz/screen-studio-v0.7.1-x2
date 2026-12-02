//! Optional post-processing only. No FFmpeg dependency for native capture.
use std::{error::Error, ffi::OsString, fs, io::ErrorKind, path::{Path, PathBuf}, process::{Command, Stdio}, time::{SystemTime, UNIX_EPOCH}};
type Res<T> = Result<T, Box<dyn Error + Send + Sync>>;
struct Scratch(PathBuf);
impl Drop for Scratch { fn drop(&mut self) { let _ = fs::remove_dir_all(&self.0); } }

pub(crate) fn ends_with_separator(path: &Path) -> bool {
    path.as_os_str()
        .as_encoded_bytes()
        .last()
        .is_some_and(|&b| std::path::is_separator(b as char))
}

pub(crate) fn resolve_program(value: Option<OsString>, default: &str) -> OsString {
    match value {
        Some(v) if !v.is_empty() && v.to_str().is_none_or(|s| !s.trim().is_empty()) => v,
        _ => OsString::from(default),
    }
}

pub(crate) fn env_program(var: &str, default: &str) -> OsString {
    resolve_program(std::env::var_os(var), default)
}

pub(crate) fn strip_verbatim_wide(path: PathBuf) -> PathBuf {
    #[cfg(windows)]
    {
        use std::os::windows::ffi::{OsStrExt, OsStringExt};
        let wide: Vec<u16> = path.as_os_str().encode_wide().collect();
        const PREFIX: [u16; 4] = [b'\\' as u16, b'\\' as u16, b'?' as u16, b'\\' as u16];
        if wide.starts_with(&PREFIX) {
            let rest = &wide[PREFIX.len()..];
            let unc = rest.len() >= 4
                && rest[0] < 128
                && (rest[0] as u8).eq_ignore_ascii_case(&b'U')
                && rest[1] < 128
                && (rest[1] as u8).eq_ignore_ascii_case(&b'N')
                && rest[2] < 128
                && (rest[2] as u8).eq_ignore_ascii_case(&b'C')
                && rest[3] == b'\\' as u16;
            if unc {
                let mut out = vec![b'\\' as u16, b'\\' as u16];
                out.extend_from_slice(&rest[4..]);
                if out.len() < 260 {
                    return PathBuf::from(OsString::from_wide(&out));
                }
            }
            let is_drive = rest.len() >= 3
                && rest[0] < 128
                && (rest[0] as u8).is_ascii_alphabetic()
                && rest[1] == b':' as u16
                && rest[2] == b'\\' as u16;
            if is_drive && rest.len() < 260 {
                return PathBuf::from(OsString::from_wide(rest));
            }
        }
    }
    path
}

pub(crate) fn ffmpeg_path(path: &Path) -> Res<PathBuf> {
    Ok(strip_verbatim_wide(fs::canonicalize(path)?))
}

/// Copy compressed video and optional audio streams into a new container.
/// Never delete the source, never overwrite output. A failed operation leaves
/// source intact. Requires an explicitly requested FFmpeg installation in PATH
/// (or SCREEN_STUDIO_FFMPEG pointing at a trusted executable).
pub fn remux(source: &Path, destination: &Path) -> Res<()> {
    if !source.is_file() { return Err("Source is not a regular file".into()); }
    if ends_with_separator(destination) {
        return Err("Destination must be a file path, not a directory".into());
    }
    match fs::symlink_metadata(destination) {
        Ok(_) => return Err("Destination already exists".into()),
        Err(e) if e.kind() == ErrorKind::NotFound => {}
        Err(e) => return Err(e.into()),
    }
    let ext = destination.extension().and_then(|s| s.to_str()).unwrap_or("").to_ascii_lowercase();
    if !matches!(ext.as_str(), "mp4" | "mkv" | "mov") { return Err("Destination must use mp4, mkv or mov extension".into()); }
    let parent = destination.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new("."));
    let parent = fs::canonicalize(parent)?;
    let source = ffmpeg_path(source)?;
    let dir = parent.join(format!(".screen-studio-remux-{}-{}", std::process::id(), SystemTime::now().duration_since(UNIX_EPOCH)?.as_nanos()));
    fs::create_dir(&dir)?;
    let scratch = Scratch(dir);
    let raw_output = scratch.0.join(format!("output.{ext}"));
    let output = strip_verbatim_wide(raw_output.clone());
    let program = env_program("SCREEN_STUDIO_FFMPEG", "ffmpeg");
    let result = Command::new(program)
        .args(["-hide_banner", "-loglevel", "error", "-nostdin", "-n", "-i"])
        .arg(&source)
        .args(["-map", "0:v:0", "-map", "0:a?", "-c", "copy"])
        .arg(&output)
        .stdin(Stdio::null())
        .output()?;
    if !result.status.success() {
        let detail = String::from_utf8_lossy(&result.stderr);
        let detail = detail.trim();
        return Err(if detail.is_empty() {
            format!("FFmpeg stream-copy failed: {}", result.status).into()
        } else {
            format!("FFmpeg stream-copy failed ({}): {detail}", result.status).into()
        });
    }
    if fs::metadata(&raw_output)?.len() == 0 { return Err("Remux produced an empty file".into()); }
    fs::OpenOptions::new().write(true).open(&raw_output)?.sync_all()?;
    fs::hard_link(&raw_output, destination)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_empty_and_whitespace_env_programs() {
        assert_eq!(resolve_program(None, "ffmpeg"), OsString::from("ffmpeg"));
        assert_eq!(resolve_program(Some(OsString::from("")), "ffmpeg"), OsString::from("ffmpeg"));
        assert_eq!(resolve_program(Some(OsString::from("   \t ")), "ffprobe"), OsString::from("ffprobe"));
        assert_eq!(resolve_program(Some(OsString::from("custom-ffmpeg")), "ffmpeg"), OsString::from("custom-ffmpeg"));
    }

    #[test]
    fn detects_trailing_path_separators() {
        assert!(ends_with_separator(Path::new("out.mp4/")));
        assert!(!ends_with_separator(Path::new("out.mp4")));
        #[cfg(windows)]
        assert!(ends_with_separator(Path::new(r"out.mp4\")));
    }

    #[cfg(windows)]
    #[test]
    fn strips_verbatim_wide_prefixes() {
        assert_eq!(strip_verbatim_wide(PathBuf::from(r"\\?\C:\dir\clip.mp4")), PathBuf::from(r"C:\dir\clip.mp4"));
        assert_eq!(strip_verbatim_wide(PathBuf::from(r"\\?\UNC\server\share\clip.mp4")), PathBuf::from(r"\\server\share\clip.mp4"));
        assert_eq!(strip_verbatim_wide(PathBuf::from(r"C:\dir\clip.mp4")), PathBuf::from(r"C:\dir\clip.mp4"));
    }

    #[test]
    fn remux_rejects_existing_and_trailing_separator_destinations() {
        let dir = std::env::temp_dir().join(format!("studio-remux-{}-{}", std::process::id(), SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos()));
        fs::create_dir(&dir).unwrap();
        let src = dir.join("src.mp4");
        let existing = dir.join("exists.mkv");
        fs::write(&src, b"dummy").unwrap();
        fs::write(&existing, b"taken").unwrap();

        let err_existing = remux(&src, &existing).unwrap_err();
        assert!(err_existing.to_string().contains("Destination already exists"), "{err_existing}");

        let sep = PathBuf::from(format!("{}{}bad.mkv/", dir.display(), std::path::MAIN_SEPARATOR));
        let err_sep = remux(&src, &sep).unwrap_err();
        assert!(err_sep.to_string().contains("not a directory"), "{err_sep}");

        let _ = fs::remove_dir_all(dir);
    }
}
