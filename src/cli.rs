use clap::Parser;

#[derive(Parser)]
#[command(name = "file-finder")]
#[command(about = "Scan directories for files of specific types", long_about = None)]
pub struct Cli {
    /// Directory to scan
    #[arg(short, long, default_value = ".")]
    pub directory: String,

    /// Maximum recursion depth (0 = current directory only)
    #[arg(short = 'r', long, default_value_t = 3)]
    pub depth: u32,

    /// File type to search for (text, binary, image, video)
    #[arg(short, long, default_value = "image")]
    pub file_type: String,

    /// Custom file extensions (comma-separated, e.g., "mp4,avi,mkv")
    #[arg(short, long)]
    pub extensions: Option<String>,

    /// Minimum file size in MB to trigger directory move
    #[arg(short = 's', long)]
    pub min_size_mb: Option<f64>,

    /// Target directory to move directories with large files
    #[arg(short = 't', long)]
    pub target_dir: Option<String>,

    /// Dry run mode: preview moves without actually moving files
    #[arg(long)]
    pub dry_run: bool,
}
