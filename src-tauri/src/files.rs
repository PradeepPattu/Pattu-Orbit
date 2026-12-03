use crate::error::{OrbitError, OrbitResult};
use crate::models::{DirectoryListing, FileEntry, FileRecord, TextPreviewResult};
use chrono::Utc;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::UNIX_EPOCH;
use uuid::Uuid;
use walkdir::WalkDir;

const MAX_TEXT_PREVIEW_BYTES: usize = 2 * 1024 * 1024;

pub fn classify_preview_kind(path: &Path, is_dir: bool) -> String {
    if is_dir {
        return "folder".to_string();
    }
    let ext = path
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();

    match ext.as_str() {
        "pdf" => "pdf",
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "svg" | "ico" | "avif" => "image",
        "mp4" | "webm" | "mkv" | "mov" | "avi" | "m4v" => "video",
        "mp3" | "wav" | "ogg" | "m4a" | "flac" | "aac" => "audio",
        "txt" | "md" | "markdown" | "json" | "ts" | "tsx" | "js" | "jsx" | "rs" | "py" | "toml"
        | "yaml" | "yml" | "css" | "html" | "xml" | "csv" | "log" | "ini" | "sql" | "ps1"
        | "sh" | "bat" | "cmd" | "c" | "cpp" | "h" | "hpp" | "java" | "go" | "env" => "text",
        _ => "other",
    }
    .to_string()
}

pub fn entry_from_path(path: &Path) -> OrbitResult<FileEntry> {
    let meta = fs::metadata(path)
        .map_err(|e| OrbitError::FileSystem(format!("Cannot access '{}': {e}", path.display())))?;
    let is_dir = meta.is_dir();
    let name = path
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| path.to_string_lossy().to_string());
    let extension = if is_dir {
        String::new()
    } else {
        path.extension()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_string()
    };
    let modified_ms = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0);

    Ok(FileEntry {
        name,
        path: path.to_string_lossy().to_string(),
        is_dir,
        size: if is_dir { 0 } else { meta.len() },
        extension,
        modified_ms,
        preview_kind: classify_preview_kind(path, is_dir),
    })
}

pub fn list_directory(path_str: &str) -> OrbitResult<DirectoryListing> {
    let target = PathBuf::from(path_str.trim());
    if !target.exists() {
        return Err(OrbitError::NotFound(format!(
            "Folder does not exist: {}",
            target.display()
        )));
    }
    if !target.is_dir() {
        return Err(OrbitError::Validation(format!(
            "Path is not a folder: {}",
            target.display()
        )));
    }

    let read_dir = fs::read_dir(&target).map_err(|e| {
        OrbitError::FileSystem(format!("Failed to read folder '{}': {e}", target.display()))
    })?;

    let mut entries = Vec::new();
    for item in read_dir {
        if let Ok(de) = item {
            if let Ok(fe) = entry_from_path(&de.path()) {
                entries.push(fe);
            }
        }
    }

    entries.sort_by(|a, b| {
        b.is_dir
            .cmp(&a.is_dir)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });

    let parent_path = target.parent().map(|p| p.to_string_lossy().to_string());
    Ok(DirectoryListing {
        current_path: target.to_string_lossy().to_string(),
        parent_path,
        entries,
    })
}

pub fn read_text_preview(path_str: &str) -> OrbitResult<TextPreviewResult> {
    let target = PathBuf::from(path_str.trim());
    let meta = fs::metadata(&target).map_err(|e| {
        OrbitError::FileSystem(format!("Unable to open '{}': {e}", target.display()))
    })?;
    if meta.is_dir() {
        return Err(OrbitError::Validation(
            "Cannot preview a folder as text".into(),
        ));
    }
    let total_size = meta.len();
    let mut file = fs::File::open(&target)?;
    let to_read = (total_size as usize).min(MAX_TEXT_PREVIEW_BYTES);
    let mut buf = vec![0u8; to_read];
    let n = file.read(&mut buf)?;
    buf.truncate(n);
    let content = String::from_utf8_lossy(&buf).into_owned();
    Ok(TextPreviewResult {
        content,
        truncated: total_size as usize > MAX_TEXT_PREVIEW_BYTES,
        size: total_size,
    })
}

pub fn rename_fs_entry(path_str: &str, new_name: &str) -> OrbitResult<FileEntry> {
    let trimmed = new_name.trim();
    if trimmed.is_empty()
        || trimmed == "."
        || trimmed == ".."
        || trimmed.contains('/')
        || trimmed.contains('\\')
        || trimmed.contains(':')
        || trimmed
            .chars()
            .any(|c| matches!(c, '<' | '>' | '"' | '|' | '?' | '*'))
    {
        return Err(OrbitError::Validation(
            "Invalid file or folder name. Special path characters are not allowed.".into(),
        ));
    }

    let source = PathBuf::from(path_str.trim());
    if !source.exists() {
        return Err(OrbitError::NotFound(format!(
            "Target does not exist: {}",
            source.display()
        )));
    }
    let parent = source.parent().ok_or_else(|| {
        OrbitError::Validation("Cannot rename a root drive or path without a parent".into())
    })?;
    let dest = parent.join(trimmed);
    if dest.exists() {
        return Err(OrbitError::Validation(format!(
            "An item named '{}' already exists in this folder",
            trimmed
        )));
    }

    fs::rename(&source, &dest).map_err(|e| {
        OrbitError::FileSystem(format!("Rename failed for '{}': {e}", source.display()))
    })?;
    entry_from_path(&dest)
}

pub fn create_file_record(
    source_path: &Path,
    mode: &str,
    managed_storage_dir: &Path,
) -> OrbitResult<FileRecord> {
    if !source_path.exists() {
        return Err(OrbitError::NotFound(format!(
            "Path not found: {}",
            source_path.display()
        )));
    }

    let meta = fs::metadata(source_path)?;
    let is_dir = meta.is_dir();
    let display_name = source_path
        .file_name()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "Item".to_string());
    let id = Uuid::new_v4().to_string();
    let original_str = source_path.to_string_lossy().to_string();

    let (stored_path, size_bytes) = if mode == "copy" {
        let dest_root = managed_storage_dir.join(&id);
        fs::create_dir_all(&dest_root)?;
        let target = dest_root.join(&display_name);
        let copied_size = if is_dir {
            copy_dir_recursive(source_path, &target)?
        } else {
            fs::copy(source_path, &target)?;
            meta.len()
        };
        (target.to_string_lossy().to_string(), copied_size)
    } else {
        let size = if is_dir {
            directory_size_limited(source_path)
        } else {
            meta.len()
        };
        (original_str.clone(), size)
    };

    Ok(FileRecord {
        id,
        mode: if mode == "copy" {
            "copy".to_string()
        } else {
            "shortcut".to_string()
        },
        original_path: original_str,
        stored_path,
        display_name,
        is_dir,
        size_bytes,
        created_at: Utc::now().to_rfc3339(),
    })
}

fn copy_dir_recursive(src: &Path, dst: &Path) -> OrbitResult<u64> {
    let mut total_bytes = 0u64;
    for entry in WalkDir::new(src).follow_links(false) {
        let entry = entry.map_err(|e| OrbitError::FileSystem(e.to_string()))?;
        let rel = entry
            .path()
            .strip_prefix(src)
            .map_err(|e| OrbitError::FileSystem(e.to_string()))?;
        let target_path = dst.join(rel);
        if entry.file_type().is_dir() {
            fs::create_dir_all(&target_path)?;
        } else if entry.file_type().is_file() {
            if let Some(parent) = target_path.parent() {
                fs::create_dir_all(parent)?;
            }
            let bytes = fs::copy(entry.path(), &target_path)?;
            total_bytes += bytes;
        }
    }
    Ok(total_bytes)
}

fn directory_size_limited(src: &Path) -> u64 {
    let mut total = 0u64;
    for entry in WalkDir::new(src).max_depth(4).into_iter().flatten() {
        if entry.file_type().is_file() {
            if let Ok(m) = entry.metadata() {
                total = total.saturating_add(m.len());
            }
        }
    }
    total
}

pub fn parse_dot_url_file(path: &Path) -> Option<String> {
    let ext = path.extension()?.to_str()?.to_ascii_lowercase();
    if ext != "url" {
        return None;
    }
    let content = fs::read_to_string(path).ok()?;
    for line in content.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed
            .strip_prefix("URL=")
            .or_else(|| trimmed.strip_prefix("url="))
        {
            let candidate = rest.trim();
            if crate::browser::validate_http_url(candidate).is_ok() {
                return Some(candidate.to_string());
            }
        }
    }
    None
}

pub fn open_path_with_os(path_str: &str) -> OrbitResult<()> {
    let p = PathBuf::from(path_str.trim());
    if !p.exists() {
        return Err(OrbitError::NotFound(format!(
            "Path does not exist: {}",
            p.display()
        )));
    }
    #[cfg(windows)]
    {
        Command::new("explorer.exe")
            .arg(&p)
            .spawn()
            .map_err(|e| OrbitError::FileSystem(format!("Could not launch item: {e}")))?;
        return Ok(());
    }
    #[cfg(not(windows))]
    {
        Err(OrbitError::FileSystem(
            "OS launcher requires Windows".into(),
        ))
    }
}

pub fn reveal_in_explorer(path_str: &str) -> OrbitResult<()> {
    let p = PathBuf::from(path_str.trim());
    if !p.exists() {
        return Err(OrbitError::NotFound(format!(
            "Path does not exist: {}",
            p.display()
        )));
    }
    #[cfg(windows)]
    {
        Command::new("explorer.exe")
            .arg(format!("/select,{}", p.display()))
            .spawn()
            .map_err(|e| OrbitError::FileSystem(format!("Could not open Explorer: {e}")))?;
        return Ok(());
    }
    #[cfg(not(windows))]
    {
        Err(OrbitError::FileSystem("Explorer requires Windows".into()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let p =
            std::env::temp_dir().join(format!("pattu-orbit-files-test-{name}-{}", Uuid::new_v4()));
        fs::create_dir_all(&p).unwrap();
        p
    }

    #[test]
    fn shortcut_mode_keeps_original_path_without_copy() {
        let root = temp_dir("shortcut");
        let storage = root.join("ManagedStorage");
        let src = root.join("sample.pdf");
        fs::write(&src, b"%PDF-1.4 sample").unwrap();

        let rec = create_file_record(&src, "shortcut", &storage).unwrap();
        assert_eq!(rec.mode, "shortcut");
        assert_eq!(rec.original_path, rec.stored_path);
        assert!(!storage.exists());

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn copy_mode_preserves_nested_folder_structure() {
        let root = temp_dir("copy");
        let storage = root.join("ManagedStorage");
        let folder = root.join("ProjectDocs");
        fs::create_dir_all(folder.join("sub/nested")).unwrap();
        fs::write(folder.join("root.txt"), b"hello").unwrap();
        fs::write(folder.join("sub/nested/deep.md"), b"# deep").unwrap();

        let rec = create_file_record(&folder, "copy", &storage).unwrap();
        assert_eq!(rec.mode, "copy");
        assert!(rec.is_dir);
        let stored = PathBuf::from(&rec.stored_path);
        assert!(stored.join("root.txt").exists());
        assert!(stored.join("sub/nested/deep.md").exists());
        // Original untouched
        assert!(folder.join("sub/nested/deep.md").exists());

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn parses_windows_dot_url_shortcut() {
        let root = temp_dir("doturl");
        let url_file = root.join("orbit.url");
        fs::write(
            &url_file,
            "[InternetShortcut]\r\nURL=https://www.youtube.com/watch?v=dQw4w9WgXcQ\r\n",
        )
        .unwrap();

        let parsed = parse_dot_url_file(&url_file);
        assert_eq!(
            parsed.as_deref(),
            Some("https://www.youtube.com/watch?v=dQw4w9WgXcQ")
        );

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn rename_rejects_traversal_and_renames_valid_name() {
        let root = temp_dir("rename");
        let f = root.join("old.txt");
        fs::write(&f, b"data").unwrap();

        assert!(rename_fs_entry(&f.to_string_lossy(), "../escape.txt").is_err());
        assert!(rename_fs_entry(&f.to_string_lossy(), "a\\b.txt").is_err());
        let renamed = rename_fs_entry(&f.to_string_lossy(), "new.txt").unwrap();
        assert_eq!(renamed.name, "new.txt");
        assert!(root.join("new.txt").exists());

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn directory_listing_sorts_folders_first() {
        let root = temp_dir("listdir");
        fs::create_dir_all(root.join("ZetaFolder")).unwrap();
        fs::write(root.join("alpha.png"), b"img").unwrap();
        let listing = list_directory(&root.to_string_lossy()).unwrap();
        assert_eq!(listing.entries.len(), 2);
        assert!(listing.entries[0].is_dir);
        assert_eq!(listing.entries[0].name, "ZetaFolder");
        assert_eq!(listing.entries[1].preview_kind, "image");

        let _ = fs::remove_dir_all(&root);
    }
}
