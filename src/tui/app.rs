use anyhow::Result;
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers, MouseEvent};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver};
use crate::file_types::FileType;
use crate::scanner;
use crate::tui::file_tree::FileTree;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppMode {
    Browse,
    ScanResults,
    Help,
    MovePreview,
    MoveExecuting,
    InputFileType,
    InputBaseDir,
    InputTargetDir,
    InputSizeThreshold,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Panel {
    DirectoryTree,
    FileDetails,
}

pub struct App {
    pub mode: AppMode,
    pub should_quit: bool,
    pub base_directory: PathBuf,
    pub status_message: Option<String>,
    pub file_tree: FileTree,

    // UI state
    pub active_panel: Panel,

    // Selection state
    pub selected_items: HashSet<PathBuf>,

    // Filter state
    pub file_type: Option<FileType>,
    pub file_extensions: Vec<String>,
    pub max_depth: u32,

    // Scan results
    pub scan_results: Option<Vec<PathBuf>>,
    pub nodes_with_matching_descendants: HashSet<usize>,
    pub descendant_scan_receiver: Option<Receiver<HashSet<usize>>>,

    // Move mode state
    pub target_directory: Option<PathBuf>,
    pub min_size_mb: Option<f64>,
    pub dry_run: bool,
    pub large_file_dirs: Option<Vec<(PathBuf, Vec<PathBuf>)>>,
    pub move_status_messages: Vec<String>,

    // Input state
    pub input_buffer: String,
    pub previous_mode: AppMode,
    pub path_suggestions: Vec<PathBuf>,

    // Execution progress
    pub move_progress: usize,
    pub move_total: usize,
    pub move_success_count: usize,
    pub move_failed_count: usize,
}

impl App {
    pub fn new() -> Result<Self> {
        let base_directory = std::env::current_dir()?;
        let file_tree = FileTree::load_from_path(&base_directory, 3)?;

        Ok(Self {
            mode: AppMode::Browse,
            should_quit: false,
            base_directory,
            status_message: None,
            file_tree,
            active_panel: Panel::DirectoryTree,
            selected_items: HashSet::new(),
            file_type: Some(FileType::Image), // Default to image files
            file_extensions: Vec::new(),
            max_depth: 3,
            scan_results: None,
            nodes_with_matching_descendants: HashSet::new(),
            descendant_scan_receiver: None,
            target_directory: None,
            min_size_mb: Some(10.0), // Default 10 MB threshold
            dry_run: true, // Default to safe mode
            large_file_dirs: None,
            move_status_messages: Vec::new(),
            input_buffer: String::new(),
            previous_mode: AppMode::Browse,
            path_suggestions: Vec::new(),
            move_progress: 0,
            move_total: 0,
            move_success_count: 0,
            move_failed_count: 0,
        })
    }

    pub fn handle_key_event(&mut self, key: KeyEvent) -> Result<()> {
        // Global keys
        match key.code {
            KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => {
                self.should_quit = true;
                return Ok(());
            }
            KeyCode::Char('q') => {
                self.should_quit = true;
                return Ok(());
            }
            KeyCode::Char('h') | KeyCode::F(1) => {
                self.toggle_help();
                return Ok(());
            }
            KeyCode::Esc => {
                match self.mode {
                    AppMode::Help | AppMode::MovePreview | AppMode::MoveExecuting => {
                        self.mode = AppMode::Browse;
                        self.status_message = None;
                    }
                    AppMode::InputFileType | AppMode::InputBaseDir | AppMode::InputTargetDir | AppMode::InputSizeThreshold => {
                        // Cancel input and return to previous mode
                        self.mode = self.previous_mode;
                        self.input_buffer.clear();
                        self.status_message = Some("Input cancelled".to_string());
                    }
                    _ => {}
                }
                return Ok(());
            }
            _ => {}
        }

        // Mode-specific keys
        match self.mode {
            AppMode::Browse | AppMode::ScanResults => self.handle_browse_keys(key)?,
            AppMode::Help => {}, // Help mode only responds to Esc (handled above)
            AppMode::MovePreview => self.handle_move_preview_keys(key)?,
            AppMode::MoveExecuting => {}, // Executing mode is non-interactive
            AppMode::InputFileType | AppMode::InputBaseDir | AppMode::InputTargetDir | AppMode::InputSizeThreshold => {
                self.handle_input_keys(key)?;
            }
        }

        Ok(())
    }

    fn handle_browse_keys(&mut self, key: KeyEvent) -> Result<()> {
        match key.code {
            // Navigation with arrow keys
            KeyCode::Up => {
                self.file_tree.navigate_up();
            }
            KeyCode::Down => {
                self.file_tree.navigate_down();
            }
            KeyCode::Left => {
                self.file_tree.navigate_left()?;
            }
            KeyCode::Right => {
                self.file_tree.navigate_right()?;
            }
            // Vim-style navigation
            KeyCode::Char('k') => {
                self.file_tree.navigate_up();
            }
            KeyCode::Char('j') => {
                self.file_tree.navigate_down();
            }
            KeyCode::Char('h') => {
                self.file_tree.navigate_left()?;
            }
            KeyCode::Char('l') => {
                self.file_tree.navigate_right()?;
            }
            // Enter to toggle expand/collapse
            KeyCode::Enter => {
                self.file_tree.toggle_expand()?;
            }
            // Space to toggle selection
            KeyCode::Char(' ') => {
                self.toggle_selection();
            }
            // 's' to start scan
            KeyCode::Char('s') => {
                self.start_scan()?;
            }
            // 'm' to enter move mode
            KeyCode::Char('m') => {
                self.start_move_preview()?;
            }
            // 'f' to change file type filter
            KeyCode::Char('f') => {
                self.previous_mode = self.mode;
                self.mode = AppMode::InputFileType;
                self.input_buffer.clear();
                self.status_message = Some("Select file type: 1=Image, 2=Video, 3=Text, 4=Binary".to_string());
            }
            // 'b' to change base directory
            KeyCode::Char('b') => {
                self.previous_mode = self.mode;
                self.mode = AppMode::InputBaseDir;
                self.input_buffer.clear();
                self.status_message = Some("Enter base directory path:".to_string());
            }
            // 't' to change target directory
            KeyCode::Char('t') => {
                self.previous_mode = self.mode;
                self.mode = AppMode::InputTargetDir;
                self.input_buffer.clear();
                self.status_message = Some("Enter target directory path:".to_string());
            }
            // 'z' to change size threshold
            KeyCode::Char('z') => {
                self.previous_mode = self.mode;
                self.mode = AppMode::InputSizeThreshold;
                self.input_buffer = self.min_size_mb.unwrap_or(10.0).to_string();
                self.status_message = Some("Enter size threshold in MB:".to_string());
            }
            // 'a' to toggle select/deselect all visible items
            KeyCode::Char('a') => {
                self.toggle_select_all_visible();
            }
            // 'A' to deselect all (kept for explicit deselect)
            KeyCode::Char('A') => {
                self.selected_items.clear();
                self.status_message = Some("All items deselected".to_string());
            }
            // Tab to switch panels
            KeyCode::Tab => {
                self.switch_panel();
            }
            _ => {}
        }
        Ok(())
    }

    pub fn handle_mouse_event(&mut self, _mouse: MouseEvent) -> Result<()> {
        // Placeholder for mouse event handling
        // Will be implemented in Phase 7
        Ok(())
    }

    pub fn on_tick(&mut self) -> Result<()> {
        // Check for background descendant scan results
        if let Some(ref receiver) = self.descendant_scan_receiver {
            if let Ok(results) = receiver.try_recv() {
                self.nodes_with_matching_descendants = results;
                self.descendant_scan_receiver = None; // Computation complete
                self.status_message = Some("Descendant scan complete".to_string());
            }
        }
        Ok(())
    }

    fn toggle_help(&mut self) {
        self.mode = if self.mode == AppMode::Help {
            AppMode::Browse
        } else {
            AppMode::Help
        };
    }

    pub fn get_current_filter_name(&self) -> String {
        if let Some(ref file_type) = self.file_type {
            match file_type {
                FileType::Image => "image".to_string(),
                FileType::Video => "video".to_string(),
                FileType::Text => "text".to_string(),
                FileType::Binary => "binary".to_string(),
            }
        } else if !self.file_extensions.is_empty() {
            "custom".to_string()
        } else {
            "none".to_string()
        }
    }

    pub fn switch_panel(&mut self) {
        self.active_panel = match self.active_panel {
            Panel::DirectoryTree => Panel::FileDetails,
            Panel::FileDetails => Panel::DirectoryTree,
        };
    }

    pub fn toggle_selection(&mut self) {
        if let Some(path) = self.file_tree.get_current_path() {
            if self.selected_items.contains(&path) {
                self.selected_items.remove(&path);
            } else {
                self.selected_items.insert(path);
            }
        }
    }

    fn toggle_select_all_visible(&mut self) {
        let visible_paths: Vec<PathBuf> = self.file_tree
            .visible_nodes()
            .filter_map(|idx| self.file_tree.nodes.get(idx).map(|n| n.path.clone()))
            .collect();

        // Check if all visible items are already selected
        let all_selected = visible_paths.iter()
            .all(|path| self.selected_items.contains(path));

        if all_selected {
            // Deselect all visible items
            for path in &visible_paths {
                self.selected_items.remove(path);
            }
            self.status_message = Some("All visible items deselected".to_string());
        } else {
            // Select all visible items
            for path in visible_paths {
                self.selected_items.insert(path);
            }
            self.status_message = Some(format!("Selected {} items", self.selected_items.len()));
        }
    }

    fn start_scan(&mut self) -> Result<()> {
        // Get extensions to search for
        let extensions: Vec<&str> = if !self.file_extensions.is_empty() {
            self.file_extensions.iter().map(|s| s.as_str()).collect()
        } else if let Some(ref file_type) = self.file_type {
            file_type.extensions()
        } else {
            return Ok(());
        };

        // Perform scan
        let results = scanner::scan_directory(
            &self.base_directory,
            &extensions,
            self.max_depth,
        )?;

        let count = results.len();
        self.scan_results = Some(results.clone());
        self.mode = AppMode::ScanResults;
        self.status_message = Some(format!("Found {} matching file(s), computing descendants...", count));

        // Clear previous descendant results
        self.nodes_with_matching_descendants.clear();

        // Spawn background thread to compute matching descendants
        let (tx, rx) = channel();
        self.descendant_scan_receiver = Some(rx);

        // Clone data needed for background computation
        let scan_results = results;
        let nodes = self.file_tree.nodes.clone();

        std::thread::spawn(move || {
            let mut matching_nodes = HashSet::new();

            // For each node, check if it or its descendants have matches
            for (node_index, _node) in nodes.iter().enumerate() {
                if Self::check_node_has_matching_descendants(node_index, &nodes, &scan_results) {
                    matching_nodes.insert(node_index);
                }
            }

            // Send results back to main thread
            let _ = tx.send(matching_nodes);
        });

        Ok(())
    }

    // Static helper method for background thread
    fn check_node_has_matching_descendants(
        node_index: usize,
        nodes: &[crate::tui::file_tree::FileTreeNode],
        scan_results: &[PathBuf],
    ) -> bool {
        // Check if this node itself is a match
        let node = &nodes[node_index];
        if scan_results.contains(&node.path) {
            return true;
        }

        // Recursively check all children
        for &child_index in &node.children_indices {
            if Self::check_node_has_matching_descendants(child_index, nodes, scan_results) {
                return true;
            }
        }

        false
    }

    pub fn is_file_in_scan_results(&self, path: &PathBuf) -> bool {
        self.scan_results
            .as_ref()
            .map(|results| results.contains(path))
            .unwrap_or(false)
    }

    pub fn has_matching_descendants(&self, node_index: usize) -> bool {
        // Use cached results from background computation
        self.nodes_with_matching_descendants.contains(&node_index)
    }

    pub fn get_title(&self) -> String {
        format!("File Finder TUI - {}", self.base_directory.display())
    }

    fn start_move_preview(&mut self) -> Result<()> {
        // For now, use a simple default target directory (user's home + "/moved_files")
        // In a future enhancement, this could be an input dialog
        let home_dir = std::env::var("HOME")
            .or_else(|_| std::env::var("USERPROFILE"))
            .unwrap_or_else(|_| ".".to_string());

        let default_target = PathBuf::from(home_dir).join("moved_files");
        self.target_directory = Some(default_target);

        // Get extensions to search for
        let extensions: Vec<&str> = if !self.file_extensions.is_empty() {
            self.file_extensions.iter().map(|s| s.as_str()).collect()
        } else if let Some(ref file_type) = self.file_type {
            file_type.extensions()
        } else {
            self.status_message = Some("Please set a file type filter first (press 'f')".to_string());
            return Ok(());
        };

        // Find directories with large files
        let dirs_with_large_files = scanner::find_dirs_with_large_files(
            &self.base_directory,
            &extensions,
            self.min_size_mb.unwrap_or(10.0),
            self.max_depth,
        )?;

        if dirs_with_large_files.is_empty() {
            self.status_message = Some(format!(
                "No directories found with files larger than {} MB",
                self.min_size_mb.unwrap_or(10.0)
            ));
            return Ok(());
        }

        let count = dirs_with_large_files.len();
        self.large_file_dirs = Some(dirs_with_large_files);
        self.mode = AppMode::MovePreview;
        self.status_message = Some(format!(
            "Found {} director{} to move (DRY RUN mode)",
            count,
            if count == 1 { "y" } else { "ies" }
        ));

        Ok(())
    }

    fn handle_move_preview_keys(&mut self, key: KeyEvent) -> Result<()> {
        match key.code {
            // 'd' to toggle dry-run mode
            KeyCode::Char('d') => {
                self.dry_run = !self.dry_run;
                self.status_message = Some(format!(
                    "Dry run mode: {}",
                    if self.dry_run { "ON (safe)" } else { "OFF (will execute)" }
                ));
            }
            // 'r' to refresh/re-scan
            KeyCode::Char('r') => {
                self.start_move_preview()?;
            }
            // 't' to change target directory
            KeyCode::Char('t') => {
                self.previous_mode = AppMode::MovePreview;
                self.mode = AppMode::InputTargetDir;
                self.input_buffer.clear();
                self.status_message = Some("Enter target directory path:".to_string());
            }
            // 'z' to change size threshold
            KeyCode::Char('z') => {
                self.previous_mode = AppMode::MovePreview;
                self.mode = AppMode::InputSizeThreshold;
                self.input_buffer = self.min_size_mb.unwrap_or(10.0).to_string();
                self.status_message = Some("Enter size threshold in MB:".to_string());
            }
            // '+' to increase size threshold
            KeyCode::Char('+') | KeyCode::Char('=') => {
                if let Some(ref mut size) = self.min_size_mb {
                    *size += 5.0;
                    self.status_message = Some(format!("Size threshold: {:.1} MB", size));
                }
            }
            // '-' to decrease size threshold
            KeyCode::Char('-') | KeyCode::Char('_') => {
                if let Some(ref mut size) = self.min_size_mb {
                    *size = (*size - 5.0).max(1.0);
                    self.status_message = Some(format!("Size threshold: {:.1} MB", size));
                }
            }
            // 'x' to execute moves
            KeyCode::Char('x') => {
                self.execute_moves()?;
            }
            _ => {}
        }
        Ok(())
    }

    fn handle_input_keys(&mut self, key: KeyEvent) -> Result<()> {
        match key.code {
            KeyCode::Char(c) => {
                self.input_buffer.push(c);
                // Update path suggestions for directory inputs
                if matches!(self.mode, AppMode::InputBaseDir | AppMode::InputTargetDir) {
                    self.update_path_suggestions();
                }
            }
            KeyCode::Backspace => {
                self.input_buffer.pop();
                // Update path suggestions after backspace
                if matches!(self.mode, AppMode::InputBaseDir | AppMode::InputTargetDir) {
                    self.update_path_suggestions();
                }
            }
            KeyCode::Tab => {
                // Autocomplete with first suggestion
                if !self.path_suggestions.is_empty() {
                    if let Some(suggestion) = self.path_suggestions.first() {
                        self.input_buffer = suggestion.to_string_lossy().to_string();
                        self.update_path_suggestions();
                    }
                }
            }
            KeyCode::Enter => {
                self.process_input()?;
            }
            _ => {}
        }
        Ok(())
    }

    fn update_path_suggestions(&mut self) {
        self.path_suggestions.clear();

        if self.input_buffer.is_empty() {
            return;
        }

        // Expand ~ to home directory
        let expanded_input = if self.input_buffer.starts_with('~') {
            let home = std::env::var("HOME")
                .or_else(|_| std::env::var("USERPROFILE"))
                .unwrap_or_else(|_| ".".to_string());
            self.input_buffer.replacen('~', &home, 1)
        } else {
            self.input_buffer.clone()
        };

        let input_path = PathBuf::from(&expanded_input);

        // Determine the directory to search and the prefix to match
        let (search_dir, prefix) = if expanded_input.ends_with('/') || expanded_input.ends_with('\\') {
            // User is browsing inside a directory
            (input_path.clone(), String::new())
        } else {
            // User is typing a name - search parent directory
            let parent = input_path.parent().unwrap_or_else(|| Path::new("."));
            let filename = input_path
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .to_string();
            (parent.to_path_buf(), filename)
        };

        // Read directory and find matches
        if let Ok(entries) = std::fs::read_dir(&search_dir) {
            for entry in entries.flatten() {
                if let Ok(file_type) = entry.file_type() {
                    if file_type.is_dir() {
                        let name = entry.file_name().to_string_lossy().to_string();

                        // Filter by prefix
                        if prefix.is_empty() || name.to_lowercase().starts_with(&prefix.to_lowercase()) {
                            self.path_suggestions.push(entry.path());
                        }
                    }
                }
            }
        }

        // Sort suggestions
        self.path_suggestions.sort();

        // Limit to 5 suggestions
        self.path_suggestions.truncate(5);
    }

    fn process_input(&mut self) -> Result<()> {
        let input = self.input_buffer.trim().to_string();

        match self.mode {
            AppMode::InputFileType => {
                // Simple number selection
                match input.as_str() {
                    "1" => {
                        self.file_type = Some(FileType::Image);
                        self.status_message = Some("Filter set to: Image".to_string());
                    }
                    "2" => {
                        self.file_type = Some(FileType::Video);
                        self.status_message = Some("Filter set to: Video".to_string());
                    }
                    "3" => {
                        self.file_type = Some(FileType::Text);
                        self.status_message = Some("Filter set to: Text".to_string());
                    }
                    "4" => {
                        self.file_type = Some(FileType::Binary);
                        self.status_message = Some("Filter set to: Binary".to_string());
                    }
                    _ => {
                        self.status_message = Some("Invalid selection. Use 1-4.".to_string());
                    }
                }
            }
            AppMode::InputBaseDir => {
                // Expand ~ to home directory
                let expanded_path = if input.starts_with('~') {
                    let home = std::env::var("HOME")
                        .or_else(|_| std::env::var("USERPROFILE"))
                        .unwrap_or_else(|_| ".".to_string());
                    PathBuf::from(input.replacen('~', &home, 1))
                } else {
                    PathBuf::from(input)
                };

                if expanded_path.exists() && expanded_path.is_dir() {
                    self.base_directory = expanded_path.clone();

                    // Reset state when changing directory
                    self.selected_items.clear();
                    self.scan_results = None;
                    self.large_file_dirs = None;
                    self.nodes_with_matching_descendants.clear();
                    self.descendant_scan_receiver = None;

                    // Load new file tree
                    match FileTree::load_from_path(&expanded_path, self.max_depth) {
                        Ok(tree) => {
                            self.file_tree = tree;
                            self.status_message = Some(format!("Base directory changed to: {}", expanded_path.display()));
                        }
                        Err(e) => {
                            self.status_message = Some(format!("Failed to load directory: {}", e));
                        }
                    }
                } else {
                    self.status_message = Some(format!("Invalid directory path: {}", expanded_path.display()));
                }
            }
            AppMode::InputTargetDir => {
                // Expand ~ to home directory
                let expanded_path = if input.starts_with('~') {
                    let home = std::env::var("HOME")
                        .or_else(|_| std::env::var("USERPROFILE"))
                        .unwrap_or_else(|_| ".".to_string());
                    PathBuf::from(input.replacen('~', &home, 1))
                } else {
                    PathBuf::from(input)
                };

                self.target_directory = Some(expanded_path.clone());
                self.status_message = Some(format!("Target directory set to: {}", expanded_path.display()));
            }
            AppMode::InputSizeThreshold => {
                // Parse size threshold
                match input.parse::<f64>() {
                    Ok(size) if size > 0.0 && size <= 10000.0 => {
                        self.min_size_mb = Some(size);
                        self.status_message = Some(format!("Size threshold set to: {:.1} MB", size));
                    }
                    Ok(size) if size <= 0.0 => {
                        self.status_message = Some("Size must be greater than 0 MB".to_string());
                    }
                    Ok(_) => {
                        self.status_message = Some("Size must be less than 10000 MB (10 GB)".to_string());
                    }
                    Err(_) => {
                        self.status_message = Some("Invalid number. Please enter a valid size in MB.".to_string());
                    }
                }
            }
            _ => {}
        }

        self.mode = self.previous_mode;
        self.input_buffer.clear();
        Ok(())
    }

    fn execute_moves(&mut self) -> Result<()> {
        if self.dry_run {
            self.status_message = Some("Dry run mode is ON. Turn it off with 'd' to execute.".to_string());
            return Ok(());
        }

        let target_dir = match &self.target_directory {
            Some(dir) => dir.clone(),
            None => {
                self.status_message = Some("No target directory set. Press 't' to set one.".to_string());
                return Ok(());
            }
        };

        let dirs_to_move = match &self.large_file_dirs {
            Some(dirs) => dirs.clone(),
            None => {
                self.status_message = Some("No directories to move".to_string());
                return Ok(());
            }
        };

        // Reset progress counters
        self.move_progress = 0;
        self.move_total = dirs_to_move.len();
        self.move_success_count = 0;
        self.move_failed_count = 0;
        self.move_status_messages.clear();

        self.mode = AppMode::MoveExecuting;
        self.status_message = Some(format!("Executing moves for {} directories...", self.move_total));

        // Execute moves
        for (dir_path, _files) in &dirs_to_move {
            self.move_progress += 1;

            match scanner::move_directory(dir_path, &target_dir) {
                Ok(new_path) => {
                    self.move_success_count += 1;
                    self.move_status_messages.push(format!(
                        "✓ Moved: {} -> {}",
                        dir_path.display(),
                        new_path.display()
                    ));
                }
                Err(e) => {
                    self.move_failed_count += 1;
                    self.move_status_messages.push(format!(
                        "✗ Failed: {} ({})",
                        dir_path.display(),
                        e
                    ));
                }
            }
        }

        self.status_message = Some(format!(
            "Move complete: {} succeeded, {} failed",
            self.move_success_count,
            self.move_failed_count
        ));

        // Reload file tree to reflect changes
        self.file_tree = FileTree::load_from_path(&self.base_directory, self.max_depth)?;

        Ok(())
    }
}
