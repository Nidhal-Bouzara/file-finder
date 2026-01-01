mod cli;
mod file_types;
mod scanner;

use clap::Parser;
use cli::Cli;
use file_types::FileType;
use scanner::{find_dirs_with_large_files, get_file_size_mb, move_directory, scan_directory};
use std::path::Path;

fn main() {
    let cli = Cli::parse();

    // Expand tilde in directory path
    let dir_path = expand_tilde(&cli.directory);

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
        handle_move_mode(&cli, &dir_path, &extensions, min_size_mb, target_dir_str);
    } else if cli.min_size_mb.is_some() || cli.target_dir.is_some() {
        eprintln!(
            "Error: Both --min-size-mb and --target-dir must be specified together for move mode"
        );
        std::process::exit(1);
    } else {
        handle_scan_mode(&dir_path, &extensions, cli.depth);
    }
}

fn expand_tilde(path: &str) -> String {
    if path.starts_with("~/") {
        if let Some(home) = std::env::var_os("HOME") {
            let home_path = Path::new(&home);
            return home_path
                .join(&path[2..])
                .to_string_lossy()
                .to_string();
        }
    }
    path.to_string()
}

fn handle_move_mode(
    cli: &Cli,
    dir_path: &str,
    extensions: &[&str],
    min_size_mb: f64,
    target_dir_str: &str,
) {
    let target_dir = expand_tilde(target_dir_str);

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

    match find_dirs_with_large_files(Path::new(dir_path), extensions, min_size_mb, cli.depth) {
        Ok(dirs_with_large_files) => {
            if dirs_with_large_files.is_empty() {
                println!("No directories found with files >= {} MB", min_size_mb);
            } else {
                print_found_directories(&dirs_with_large_files);

                if cli.dry_run {
                    preview_moves(&dirs_with_large_files, &target_dir);
                } else {
                    execute_moves(&dirs_with_large_files, &target_dir);
                }
            }
        }
        Err(e) => {
            eprintln!("Error scanning for large files: {}", e);
            std::process::exit(1);
        }
    }
}

fn handle_scan_mode(dir_path: &str, extensions: &[&str], depth: u32) {
    println!();

    match scan_directory(Path::new(dir_path), extensions, depth) {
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

fn print_found_directories(dirs_with_large_files: &[(std::path::PathBuf, Vec<std::path::PathBuf>)]) {
    println!(
        "Found {} directory(ies) with large files:",
        dirs_with_large_files.len()
    );
    println!();

    for (dir, large_files) in dirs_with_large_files {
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
}

fn preview_moves(
    dirs_with_large_files: &[(std::path::PathBuf, Vec<std::path::PathBuf>)],
    target_dir: &str,
) {
    println!("Would move the following directories to: {}", target_dir);
    println!();

    for (dir, _) in dirs_with_large_files {
        let dir_name = dir.file_name().unwrap_or_default().to_string_lossy();
        let target_path = Path::new(target_dir).join(dir_name.as_ref());
        println!("  {} -> {}", dir.display(), target_path.display());
    }

    println!();
    println!(
        "DRY RUN: {} directory(ies) would be moved (use without --dry-run to actually move)",
        dirs_with_large_files.len()
    );
}

fn execute_moves(
    dirs_with_large_files: &[(std::path::PathBuf, Vec<std::path::PathBuf>)],
    target_dir: &str,
) {
    println!("Moving directories to: {}", target_dir);
    println!();

    let mut moved_count = 0;
    let mut failed_count = 0;

    for (dir, _) in dirs_with_large_files {
        match move_directory(dir, Path::new(target_dir)) {
            Ok(new_path) => {
                println!("✓ Moved: {} -> {}", dir.display(), new_path.display());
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
