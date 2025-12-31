use std::fs;
use std::path::{Path, PathBuf};
use clap::Parser;

#[derive(Parser)]
#[command(name = "file-finder")]
#[command(about = "Scan directories for files of specific types", long_about = None)]
struct Cli {
    /// Directory to scan
    #[arg(short, long, default_value = ".")]
    directory: String,

    /// Maximum recursion depth (0 = current directory only)
    #[arg(short = 'r', long, default_value_t = 3)]
    depth: u32,

    /// File type to search for (text, binary, image, video)
    #[arg(short, long, default_value = "image")]
    file_type: String,

    /// Custom file extensions (comma-separated, e.g., "mp4,avi,mkv")
    #[arg(short, long)]
    extensions: Option<String>,
}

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

    fn from_string(s: &str) -> Option<Self> {
        match s.to_lowercase().as_str() {
            "text" => Some(FileType::Text),
            "binary" => Some(FileType::Binary),
            "image" => Some(FileType::Image),
            "video" => Some(FileType::Video),
            _ => None,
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
    let cli = Cli::parse();

    // Expand tilde in directory path
    let dir_path = if cli.directory.starts_with("~/") {
        if let Some(home) = std::env::var_os("HOME") {
            let home_path = Path::new(&home);
            home_path.join(&cli.directory[2..]).to_string_lossy().to_string()
        } else {
            cli.directory.clone()
        }
    } else {
        cli.directory.clone()
    };

    // Determine file type and get extensions
    let file_type = if cli.extensions.is_some() {
        None
    } else {
        match FileType::from_string(&cli.file_type) {
            Some(ft) => Some(ft),
            None => {
                eprintln!("Invalid file type: '{}'. Valid types: text, binary, image, video", cli.file_type);
                std::process::exit(1);
            }
        }
    };

    // Build extensions vector
    let extensions_vec: Vec<String>;
    let extensions: Vec<&str> = if let Some(custom_exts) = &cli.extensions {
        extensions_vec = custom_exts
            .split(',')
            .map(|s| s.trim().to_lowercase())
            .collect();
        extensions_vec.iter().map(|s| s.as_str()).collect()
    } else if let Some(ref ft) = file_type {
        ft.extensions()
    } else {
        vec![]
    };

    println!("Scanning directory: {}", dir_path);
    println!("Recursion depth: {}", cli.depth);
    println!("Extensions: {}", extensions.join(", "));
    println!();

    match scan_directory(Path::new(&dir_path), &extensions, cli.depth) {
        Ok(files) => {
            println!("Found {} file(s):", files.len());
            for file in &files {
                println!("  {}", file.display());
            }
        }
        Err(e) => {
            eprintln!("Error scanning directory: {}", e);
            std::process::exit(1);
        }
    }
}
