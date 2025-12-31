use clap::Parser;
use std::fs;
use std::path::{Path, PathBuf};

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

    /// Minimum file size in MB to trigger directory move
    #[arg(short = 's', long)]
    min_size_mb: Option<f64>,

    /// Target directory to move directories with large files
    #[arg(short = 't', long)]
    target_dir: Option<String>,

    /// Dry run mode: preview moves without actually moving files
    #[arg(long)]
    dry_run: bool,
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

fn get_file_size_mb(path: &Path) -> Result<f64, std::io::Error> {
    let metadata = fs::metadata(path)?;
    let size_bytes = metadata.len();
    Ok(size_bytes as f64 / (1024.0 * 1024.0))
}

fn find_dirs_with_large_files(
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

fn move_directory(source: &Path, target_base: &Path) -> Result<PathBuf, std::io::Error> {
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
            home_path
                .join(&cli.directory[2..])
                .to_string_lossy()
                .to_string()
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
                eprintln!(
                    "Invalid file type: '{}'. Valid types: text, binary, image, video",
                    cli.file_type
                );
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

    // Check if we're in move mode
    if let (Some(min_size_mb), Some(target_dir_str)) = (cli.min_size_mb, &cli.target_dir) {
        // Expand tilde in target directory path
        let target_dir = if target_dir_str.starts_with("~/") {
            if let Some(home) = std::env::var_os("HOME") {
                let home_path = Path::new(&home);
                home_path
                    .join(&target_dir_str[2..])
                    .to_string_lossy()
                    .to_string()
            } else {
                target_dir_str.clone()
            }
        } else {
            target_dir_str.clone()
        };

        if cli.dry_run {
            println!(
                "DRY RUN MODE: Previewing directories with files >= {} MB that would be moved to {}",
                min_size_mb, target_dir
            );
        } else {
            println!(
                "Move mode: Moving directories with files >= {} MB to {}",
                min_size_mb, target_dir
            );
        }
        println!();

        match find_dirs_with_large_files(Path::new(&dir_path), &extensions, min_size_mb, cli.depth)
        {
            Ok(dirs_with_large_files) => {
                if dirs_with_large_files.is_empty() {
                    println!("No directories found with files >= {} MB", min_size_mb);
                } else {
                    println!(
                        "Found {} directory(ies) with large files:",
                        dirs_with_large_files.len()
                    );
                    println!();

                    for (dir, large_files) in &dirs_with_large_files {
                        println!("Directory: {}", dir.display());
                        println!("  Large files:");
                        for file in large_files {
                            match get_file_size_mb(file) {
                                Ok(size) => println!("    {} ({:.2} MB)", file.display(), size),
                                Err(_) => println!("    {}", file.display()),
                            }
                        }
                        println!();
                    }

                    if cli.dry_run {
                        println!("Would move the following directories to: {}", target_dir);
                        println!();

                        for (dir, _) in &dirs_with_large_files {
                            let dir_name = dir.file_name().unwrap_or_default().to_string_lossy();
                            let target_path = Path::new(&target_dir).join(dir_name.as_ref());
                            println!("  {} -> {}", dir.display(), target_path.display());
                        }

                        println!();
                        println!(
                            "DRY RUN: {} directory(ies) would be moved (use without --dry-run to actually move)",
                            dirs_with_large_files.len()
                        );
                    } else {
                        println!("Moving directories to: {}", target_dir);
                        println!();

                        let mut moved_count = 0;
                        let mut failed_count = 0;

                        for (dir, _) in &dirs_with_large_files {
                            match move_directory(dir, Path::new(&target_dir)) {
                                Ok(new_path) => {
                                    println!(
                                        "✓ Moved: {} -> {}",
                                        dir.display(),
                                        new_path.display()
                                    );
                                    moved_count += 1;
                                }
                                Err(e) => {
                                    eprintln!("✗ Failed to move {}: {}", dir.display(), e);
                                    failed_count += 1;
                                }
                            }
                        }

                        println!();
                        println!("Summary: {} moved, {} failed", moved_count, failed_count);
                    }
                }
            }
            Err(e) => {
                eprintln!("Error scanning for large files: {}", e);
                std::process::exit(1);
            }
        }
    } else if cli.min_size_mb.is_some() || cli.target_dir.is_some() {
        eprintln!(
            "Error: Both --min-size-mb and --target-dir must be specified together for move mode"
        );
        std::process::exit(1);
    } else {
        // Regular scan mode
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
}
