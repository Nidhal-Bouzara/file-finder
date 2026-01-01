use std::fs;
use std::path::{Path, PathBuf};

/// Get file size in megabytes
pub fn get_file_size_mb(path: &Path) -> Result<f64, std::io::Error> {
    let metadata = fs::metadata(path)?;
    let size_bytes = metadata.len();
    Ok(size_bytes as f64 / (1024.0 * 1024.0))
}

/// Find directories containing files larger than the specified size
pub fn find_dirs_with_large_files(
    base_dir: &Path,
    extensions: &[&str],
    min_size_mb: f64,
    max_depth: u32,
) -> Result<Vec<(PathBuf, Vec<PathBuf>)>, std::io::Error> {
    let mut dirs_with_large_files = Vec::new();
    scan_for_large_files(
        base_dir,
        extensions,
        min_size_mb,
        max_depth,
        0,
        &mut dirs_with_large_files,
    )?;
    Ok(dirs_with_large_files)
}

fn scan_for_large_files(
    dir: &Path,
    extensions: &[&str],
    min_size_mb: f64,
    max_depth: u32,
    current_depth: u32,
    dirs_with_large_files: &mut Vec<(PathBuf, Vec<PathBuf>)>,
) -> Result<(), std::io::Error> {
    if current_depth > max_depth {
        return Ok(());
    }

    if !dir.is_dir() {
        return Ok(());
    }

    let mut large_files_in_dir = Vec::new();

    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();

        if path.is_dir() {
            scan_for_large_files(
                &path,
                extensions,
                min_size_mb,
                max_depth,
                current_depth + 1,
                dirs_with_large_files,
            )?;
        } else if path.is_file() {
            if let Some(ext) = path.extension() {
                if let Some(ext_str) = ext.to_str() {
                    if extensions.contains(&ext_str.to_lowercase().as_str()) {
                        match get_file_size_mb(&path) {
                            Ok(size_mb) => {
                                if size_mb >= min_size_mb {
                                    large_files_in_dir.push(path);
                                }
                            }
                            Err(e) => {
                                eprintln!(
                                    "Warning: Could not get size for {}: {}",
                                    path.display(),
                                    e
                                );
                            }
                        }
                    }
                }
            }
        }
    }

    if !large_files_in_dir.is_empty() {
        dirs_with_large_files.push((dir.to_path_buf(), large_files_in_dir));
    }

    Ok(())
}

/// Move a directory to a target location
pub fn move_directory(source: &Path, target_base: &Path) -> Result<PathBuf, std::io::Error> {
    if !target_base.exists() {
        fs::create_dir_all(target_base)?;
    }

    let dir_name = source.file_name().ok_or_else(|| {
        std::io::Error::new(std::io::ErrorKind::InvalidInput, "Invalid directory name")
    })?;

    let mut target = target_base.join(dir_name);

    // Handle name conflicts by adding a number suffix
    let mut counter = 1;
    while target.exists() {
        let new_name = format!("{}_{}", dir_name.to_string_lossy(), counter);
        target = target_base.join(new_name);
        counter += 1;
    }

    fs::rename(source, &target)?;
    Ok(target)
}

/// Scan a directory for files matching the specified extensions
pub fn scan_directory(
    base_dir: &Path,
    extensions: &[&str],
    max_depth: u32,
) -> Result<Vec<PathBuf>, std::io::Error> {
    let mut found_files = Vec::new();
    scan_recursive(base_dir, extensions, max_depth, 0, &mut found_files)?;
    Ok(found_files)
}

fn scan_recursive(
    dir: &Path,
    extensions: &[&str],
    max_depth: u32,
    current_depth: u32,
    found_files: &mut Vec<PathBuf>,
) -> Result<(), std::io::Error> {
    if current_depth > max_depth {
        return Ok(());
    }

    if !dir.is_dir() {
        return Ok(());
    }

    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();

        if path.is_dir() {
            scan_recursive(&path, extensions, max_depth, current_depth + 1, found_files)?;
        } else if path.is_file() {
            if let Some(ext) = path.extension() {
                if let Some(ext_str) = ext.to_str() {
                    if extensions.contains(&ext_str.to_lowercase().as_str()) {
                        found_files.push(path);
                    }
                }
            }
        }
    }

    Ok(())
}
