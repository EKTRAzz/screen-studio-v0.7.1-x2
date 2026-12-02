//! Read-only inspection and explicit, non-destructive recovery of partial MP4 files.
//! Recovery is possible only when the source container is readable.
use std::{error::Error, fs, path::{Path, PathBuf}, process::{Command, Stdio}};
type Res<T> = Result<T, Box<dyn Error + Send + Sync>>;

pub fn is_partial(path: &Path) -> bool {
    path.file_name().and_then(|s| s.to_str()).is_some_and(|s| s.ends_with(".partial.mp4"))
}

pub fn scan(dir: &Path) -> Res<Vec<(PathBuf, u64)>> {
    let mut found = Vec::new();
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        if entry.file_type()?.is_file() && is_partial(&path) {
            found.push((path, entry.metadata()?.len()));
        }
    }
    found.sort_by(|a,b| a.0.cmp(&b.0));
    Ok(found)
}

/// Requires trusted ffprobe and ffmpeg executables; does not change the file.
/// A full decode may take considerable time for large recordings.
pub fn verify(path: &Path) -> Res<()> {
    if !path.is_file() || fs::metadata(path)?.len() == 0 {
        return Err("Recording is absent or empty".into());
    }
    let source = crate::remux::ffmpeg_path(path)?;
    let probe = crate::remux::env_program("SCREEN_STUDIO_FFPROBE", "ffprobe");
    let result = Command::new(probe).args(["-v", "error", "-select_streams", "v:0", "-show_entries", "stream=codec_name", "-of", "default=noprint_wrappers=1:nokey=1"])
        .arg(&source).stdin(Stdio::null()).output()?;
    if !result.status.success() || String::from_utf8_lossy(&result.stdout).trim().is_empty() {
        return Err(format!("No readable video stream: {}", String::from_utf8_lossy(&result.stderr).trim()).into());
    }
    let ffmpeg = crate::remux::env_program("SCREEN_STUDIO_FFMPEG", "ffmpeg");
    let result = Command::new(ffmpeg).args(["-hide_banner", "-loglevel", "error", "-nostdin", "-xerror", "-err_detect", "explode", "-i"])
        .arg(&source).args(["-map", "0:v:0", "-map", "0:a?", "-f", "null", "-"])
        .stdin(Stdio::null()).output()?;
    if !result.status.success() {
        let detail = String::from_utf8_lossy(&result.stderr);
        let detail = detail.trim();
        return Err(if detail.is_empty() {
            format!("Full decode failed: {}", result.status).into()
        } else {
            format!("Full decode failed ({}): {detail}", result.status).into()
        });
    }
    Ok(())
}

pub fn recover(source: &Path, destination: &Path) -> Res<()> {
    if !is_partial(source) { return Err("Source must end in .partial.mp4".into()); }
    let dest_exists = match fs::symlink_metadata(destination) {
        Ok(_) => true,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => false,
        Err(e) => return Err(e.into()),
    };
    if is_partial(destination) || crate::remux::ends_with_separator(destination) || dest_exists {
        return Err("Choose a new non-partial destination".into());
    }
    verify(source)?;
    crate::remux::remux(source, destination)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn matches_only_partial_mp4() {
        assert!(is_partial(Path::new("session.partial.mp4")));
        for p in ["session.mp4", "session.partial.mic.wav", "session.partial.mp4.bak"] { assert!(!is_partial(Path::new(p))); }
    }
    #[test] fn scan_is_read_only_and_filters_directories() {
        let dir=std::env::temp_dir().join(format!("studio-scan-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        fs::create_dir(&dir).unwrap();
        fs::write(dir.join("a.partial.mp4"), b"test").unwrap();
        fs::write(dir.join("b.mp4"), b"test").unwrap();
        fs::create_dir(dir.join("c.partial.mp4")).unwrap();
        let found=scan(&dir).unwrap();
        assert_eq!(found, vec![(dir.join("a.partial.mp4"),4)]);
        assert_eq!(fs::read(dir.join("a.partial.mp4")).unwrap(), b"test");
        fs::remove_dir_all(dir).unwrap();
    }
}
