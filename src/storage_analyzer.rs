use std::path::Path;
use std::process::Command;

use crate::checks::run_cmd;
use crate::runner::is_safe_user_delete_path;

#[derive(Debug, Clone)]
pub struct DiskEntry {
    pub name: String,
    pub path: String,
    pub size_bytes: u64,
    pub is_dir: bool,
}

#[derive(Debug, Clone)]
pub struct DirectoryAnalysis {
    pub path: String,
    pub total_bytes: u64,
    pub entries: Vec<DiskEntry>,
}

pub fn analyze_directory(path: &Path, limit: usize) -> Result<DirectoryAnalysis, String> {
    let target = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
    let target_str = target.to_string_lossy().into_owned();

    // Try byte-accurate du first; fall back to KiB if unsupported.
    let (out, scale) = if let Some(o) = run_cmd("du", &["-b", "--max-depth=1", "-x", &target_str])
        && !o.stdout.trim().is_empty()
    {
        (o, 1u64)
    } else if let Some(o) = run_cmd("du", &["-k", "--max-depth=1", "-x", &target_str]) {
        (o, 1024u64)
    } else {
        return Err("du command could not be executed.".to_string());
    };

    let (mut entries, mut total_bytes) = parse_du_output(&out.stdout, &target_str, scale);
    entries.sort_by_key(|e| std::cmp::Reverse(e.size_bytes));
    if total_bytes == 0 {
        total_bytes = entries.iter().map(|e| e.size_bytes).sum();
    }
    entries.truncate(limit);

    for entry in &mut entries {
        entry.is_dir = Path::new(&entry.path).is_dir();
    }

    Ok(DirectoryAnalysis {
        path: target_str,
        total_bytes,
        entries,
    })
}

pub fn parse_du_output(output: &str, root_path: &str, scale: u64) -> (Vec<DiskEntry>, u64) {
    let norm_root = root_path.trim_end_matches('/');
    let mut entries = Vec::new();
    let mut total_bytes = 0u64;

    for line in output.lines() {
        let line = line.trim_end();
        let Some((size_str, raw_path)) = line.split_once('\t') else {
            continue;
        };
        let Ok(raw_size) = size_str.trim().parse::<u64>() else {
            continue;
        };
        let size_bytes = raw_size.saturating_mul(scale);
        let p = raw_path.trim_end_matches('/');
        if p == norm_root || (norm_root.is_empty() && raw_path == "/") {
            total_bytes = size_bytes;
            continue;
        }
        let name = raw_path
            .rsplit('/')
            .find(|s| !s.is_empty())
            .unwrap_or(raw_path)
            .to_string();
        entries.push(DiskEntry {
            name,
            path: raw_path.to_string(),
            size_bytes,
            is_dir: false,
        });
    }

    (entries, total_bytes)
}

pub fn open_in_file_manager(path: &str) -> Result<(), String> {
    Command::new("xdg-open")
        .arg(path)
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("Failed to open {path}: {e}"))
}

pub fn trash_user_path(path: &Path) -> Result<String, String> {
    let home = dirs::home_dir().ok_or_else(|| "Could not determine home directory.".to_string())?;
    if !is_safe_user_delete_path(path, &home) {
        return Err("Refusing to trash a path outside your safe user directories.".to_string());
    }
    let path_str = path.to_string_lossy().into_owned();
    if let Some(out) = run_cmd("gio", &["trash", &path_str])
        && out.success
    {
        return Ok(format!("Moved to Trash: {path_str}"));
    }
    if let Some(out) = run_cmd("kioclient", &["move", &path_str, "trash:/"])
        && out.success
    {
        return Ok(format!("Moved to Trash: {path_str}"));
    }
    Err("Could not move item to Trash (tried gio trash and kioclient).".to_string())
}

pub fn format_bytes_short(bytes: u64) -> String {
    const KIB: f64 = 1024.0;
    const MIB: f64 = KIB * 1024.0;
    const GIB: f64 = MIB * 1024.0;
    let b = bytes as f64;
    if b >= GIB {
        format!("{:.1} GiB", b / GIB)
    } else if b >= MIB {
        format!("{:.1} MiB", b / MIB)
    } else if b >= KIB {
        format!("{:.0} KiB", b / KIB)
    } else {
        format!("{bytes} B")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_du_output_with_spaces_in_paths() {
        let sample = "\
1024\t/home/user/My Documents
4096\t/home/user/.cache
5120\t/home/user
";
        let (entries, total) = parse_du_output(sample, "/home/user", 1);
        assert_eq!(total, 5120);
        assert_eq!(entries.len(), 2);
        assert_eq!(entries[0].name, "My Documents");
        assert_eq!(entries[0].size_bytes, 1024);
        assert_eq!(entries[1].name, ".cache");
        assert_eq!(entries[1].size_bytes, 4096);
    }
}
