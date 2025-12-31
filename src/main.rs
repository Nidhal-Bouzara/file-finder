use std::fs;
use std::path::{Path, PathBuf};

enum ScanMode {
    NonRecursive,
    Recursive,
}

enum FileType {
    Text,
    Binary,
    Image,
    Video,
}

impl FileType {
    fn extensions(&self) -> Vec<&str> {
        match self {
            FileType::Text => vec!["txt", "md", "log", "json", "xml", "csv"],
            FileType::Binary => vec!["bin", "exe", "dll", "so"],
            FileType::Image => vec!["jpg", "jpeg", "png", "gif", "bmp", "svg", "webp"],
            FileType::Video => vec!["mp4", "avi", "mkv", "mov", "wmv", "flv", "webm"],
        }
    }
}

fn scan_directory(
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

fn main() {
    // Example usage
    let base_dir_to_scan = "~/Downloads";
    let recursion_depth = 1;
    let file_type = FileType::Image;

    let extensions = file_type.extensions();

    match scan_directory(Path::new(base_dir_to_scan), &extensions, recursion_depth) {
        Ok(files) => {
            println!("Found {} file(s):", files.len());
            for file in &files {
                println!("  {}", file.display());
            }
        }
        Err(e) => {
            eprintln!("Error scanning directory: {}", e);
        }
    }
}
