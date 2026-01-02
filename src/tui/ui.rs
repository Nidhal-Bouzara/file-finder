use crate::tui::app::{App, AppMode};
use crate::tui::theme;
use ratatui::{
    layout::{Alignment, Constraint, Direction, Layout, Rect},
    text::{Line, Span},
    widgets::{Block, Borders, Paragraph, Wrap},
    Frame,
};

pub fn render(f: &mut Frame, app: &App) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3),  // Header
            Constraint::Min(0),     // Main content
            Constraint::Length(3),  // Status bar
            Constraint::Length(1),  // Help bar
        ])
        .split(f.area());

    render_header(f, chunks[0], app);

    match app.mode {
        AppMode::Browse | AppMode::ScanResults => render_browse_mode(f, chunks[1], app),
        AppMode::Help => render_help_screen(f, chunks[1]),
        AppMode::MovePreview => render_move_preview(f, chunks[1], app),
        AppMode::MoveExecuting => render_move_executing(f, chunks[1], app),
        AppMode::InputFileType | AppMode::InputBaseDir | AppMode::InputTargetDir | AppMode::InputSizeThreshold => {
            render_input_dialog(f, chunks[1], app)
        }
    }

    render_status_bar(f, chunks[2], app);
    render_help_bar(f, chunks[3], app);
}

fn render_header(f: &mut Frame, area: Rect, app: &App) {
    let title = app.get_title();

    // Add current filter info to header
    let filter_info = match &app.file_type {
        Some(ft) => match ft {
            crate::file_types::FileType::Image => " | Filter: Image",
            crate::file_types::FileType::Video => " | Filter: Video",
            crate::file_types::FileType::Text => " | Filter: Text",
            crate::file_types::FileType::Binary => " | Filter: Binary",
        },
        None => " | Filter: None",
    };

    let full_title = format!("{}{}", title, filter_info);

    let header = Paragraph::new(full_title)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_style(theme::style_border()),
        )
        .alignment(Alignment::Left);

    f.render_widget(header, area);
}

fn render_browse_mode(f: &mut Frame, area: Rect, app: &App) {
    // Split into two panels: tree (60%) and details (40%)
    let chunks = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage(60),
            Constraint::Percentage(40),
        ])
        .split(area);

    render_file_tree(f, chunks[0], app);
    render_details_panel(f, chunks[1], app);
}

fn render_file_tree(f: &mut Frame, area: Rect, app: &App) {
    let tree = &app.file_tree;
    let visible_nodes: Vec<_> = tree.visible_nodes().collect();

    // Calculate visible area (accounting for borders)
    let visible_height = area.height.saturating_sub(2) as usize;

    // Adjust scroll offset to keep selection visible
    let scroll_offset = if tree.current_selection >= visible_height {
        tree.current_selection - visible_height + 1
    } else {
        0
    };

    let items: Vec<Line> = visible_nodes
        .iter()
        .enumerate()
        .skip(scroll_offset)
        .take(visible_height)
        .map(|(idx, &node_index)| {
            let node = &tree.nodes[node_index];
            let is_selected = idx == tree.current_selection;
            let is_item_selected = app.selected_items.contains(&node.path);
            let is_match = app.is_file_in_scan_results(&node.path);
            let has_match_in_subtree = app.has_matching_descendants(node_index);

            // Build the line content
            let indent = "  ".repeat(node.depth);

            let icon = if node.is_directory {
                if node.is_expanded {
                    "[-] "
                } else {
                    "[+] "
                }
            } else {
                "    "
            };

            let checkbox = if is_item_selected {
                "[x] "
            } else {
                "[ ] "
            };

            let name = &node.name;
            let content = format!("{}{}{}{}", indent, icon, checkbox, name);

            // Apply styling with priority:
            // 1. Selected (cursor on this item) - blue
            // 2. Direct match - green
            // 3. Directory with matches in subtree - green
            // 4. Directory without matches - cyan
            // 5. Regular file - default
            let style = if is_selected {
                theme::style_selected()
            } else if is_match || (node.is_directory && has_match_in_subtree) {
                theme::style_file_match()
            } else if node.is_directory {
                theme::style_directory()
            } else {
                theme::style_default()
            };

            Line::from(Span::styled(content, style))
        })
        .collect();

    let title = match app.mode {
        AppMode::ScanResults => format!("Directory Tree [Scan Results]"),
        _ => "Directory Tree".to_string(),
    };

    // Use active border style only if this panel is active
    let border_style = if matches!(app.active_panel, crate::tui::app::Panel::DirectoryTree) {
        theme::style_border_active()
    } else {
        theme::style_border()
    };

    let tree_widget = Paragraph::new(items)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .title(title)
                .border_style(border_style),
        );

    f.render_widget(tree_widget, area);
}

fn render_details_panel(f: &mut Frame, area: Rect, app: &App) {
    let mut details_lines: Vec<Line> = Vec::new();

    if let Some(node) = app.file_tree.get_current_node() {
        // File/Directory name
        details_lines.push(Line::from(Span::styled(
            "Selected Item",
            theme::style_directory().add_modifier(ratatui::style::Modifier::BOLD),
        )));
        details_lines.push(Line::from(""));
        details_lines.push(Line::from(format!("Name: {}", node.name)));

        // Path
        details_lines.push(Line::from(format!(
            "Path: {}",
            node.path.display()
        )));
        details_lines.push(Line::from(""));

        // Type
        let item_type = if node.is_directory {
            "Directory"
        } else {
            "File"
        };
        details_lines.push(Line::from(format!("Type: {}", item_type)));

        // Size (if file)
        if !node.is_directory {
            if let Ok(metadata) = std::fs::metadata(&node.path) {
                let size_bytes = metadata.len();
                let size_mb = size_bytes as f64 / (1024.0 * 1024.0);
                details_lines.push(Line::from(format!("Size: {:.2} MB", size_mb)));
            }
        }

        // Selection status
        details_lines.push(Line::from(""));
        let is_selected = app.selected_items.contains(&node.path);
        details_lines.push(Line::from(Span::styled(
            if is_selected { "✓ Selected" } else { "Not selected" },
            if is_selected {
                theme::style_success()
            } else {
                theme::style_default()
            },
        )));

        // Scan match status
        if app.is_file_in_scan_results(&node.path) {
            details_lines.push(Line::from(Span::styled(
                "✓ Matches scan filter",
                theme::style_file_match(),
            )));
        }

        // Actions section
        details_lines.push(Line::from(""));
        details_lines.push(Line::from(""));
        details_lines.push(Line::from(Span::styled(
            "Available Actions",
            theme::style_directory().add_modifier(ratatui::style::Modifier::BOLD),
        )));
        details_lines.push(Line::from(""));
        details_lines.push(Line::from("  Space - Toggle selection"));

        if node.is_directory {
            details_lines.push(Line::from("  Enter - Expand/collapse"));
            details_lines.push(Line::from("  →/l   - Expand directory"));
            details_lines.push(Line::from("  ←/h   - Collapse directory"));
        }

        details_lines.push(Line::from("  s     - Scan with filter"));
        details_lines.push(Line::from("  a     - Select all visible"));
        details_lines.push(Line::from("  A     - Deselect all"));
        details_lines.push(Line::from("  Tab   - Switch panels"));
    } else {
        details_lines.push(Line::from(Span::styled(
            "No item selected",
            theme::style_file_ignored(),
        )));
    }

    // Use active border style only if this panel is active
    let border_style = if matches!(app.active_panel, crate::tui::app::Panel::FileDetails) {
        theme::style_border_active()
    } else {
        theme::style_border()
    };

    let details = Paragraph::new(details_lines)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .title("File Details")
                .border_style(border_style),
        )
        .alignment(Alignment::Left)
        .wrap(Wrap { trim: true });

    f.render_widget(details, area);
}

fn render_move_preview(f: &mut Frame, area: Rect, app: &App) {
    let mut preview_lines: Vec<Line> = Vec::new();

    // Header
    preview_lines.push(Line::from(Span::styled(
        "MOVE PREVIEW",
        theme::style_directory().add_modifier(ratatui::style::Modifier::BOLD),
    )));
    preview_lines.push(Line::from(""));

    // Configuration info
    if let Some(target) = &app.target_directory {
        preview_lines.push(Line::from(vec![
            Span::styled("Target Directory: ", theme::style_default()),
            Span::styled(
                target.display().to_string(),
                theme::style_file_match(),
            ),
        ]));
    }

    preview_lines.push(Line::from(format!(
        "Size Threshold: {:.1} MB",
        app.min_size_mb.unwrap_or(10.0)
    )));

    preview_lines.push(Line::from(vec![
        Span::styled("Dry Run Mode: ", theme::style_default()),
        Span::styled(
            if app.dry_run { "ON (safe)" } else { "OFF (will execute)" },
            if app.dry_run {
                theme::style_success()
            } else {
                theme::style_warning()
            },
        ),
    ]));

    preview_lines.push(Line::from(""));
    preview_lines.push(Line::from("─".repeat(60)));
    preview_lines.push(Line::from(""));

    // List directories to be moved
    if let Some(ref dirs) = app.large_file_dirs {
        if dirs.is_empty() {
            preview_lines.push(Line::from(Span::styled(
                "No directories found matching criteria",
                theme::style_file_ignored(),
            )));
        } else {
            preview_lines.push(Line::from(Span::styled(
                format!("Directories to Move: {}", dirs.len()),
                theme::style_directory().add_modifier(ratatui::style::Modifier::BOLD),
            )));
            preview_lines.push(Line::from(""));

            for (i, (dir_path, files)) in dirs.iter().enumerate().take(20) {
                // Directory name
                let dir_name = dir_path
                    .file_name()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .to_string();

                preview_lines.push(Line::from(vec![
                    Span::styled(format!("{}. ", i + 1), theme::style_file_ignored()),
                    Span::styled(dir_name, theme::style_directory()),
                ]));

                // Show first few large files
                for file in files.iter().take(3) {
                    let file_name = file.file_name().unwrap_or_default().to_string_lossy();
                    let size_str = if let Ok(metadata) = std::fs::metadata(file) {
                        let size_mb = metadata.len() as f64 / (1024.0 * 1024.0);
                        format!("{:.2} MB", size_mb)
                    } else {
                        "? MB".to_string()
                    };

                    preview_lines.push(Line::from(vec![
                        Span::raw("   ├─ "),
                        Span::styled(file_name.to_string(), theme::style_default()),
                        Span::raw(" ("),
                        Span::styled(size_str, theme::style_warning()),
                        Span::raw(")"),
                    ]));
                }

                if files.len() > 3 {
                    preview_lines.push(Line::from(Span::styled(
                        format!("   └─ ... and {} more file(s)", files.len() - 3),
                        theme::style_file_ignored(),
                    )));
                }

                preview_lines.push(Line::from(""));
            }

            if dirs.len() > 20 {
                preview_lines.push(Line::from(Span::styled(
                    format!("... and {} more directories", dirs.len() - 20),
                    theme::style_file_ignored(),
                )));
            }
        }
    }

    preview_lines.push(Line::from(""));
    preview_lines.push(Line::from("─".repeat(60)));
    preview_lines.push(Line::from(""));

    // Controls
    preview_lines.push(Line::from(Span::styled(
        "Controls:",
        theme::style_directory().add_modifier(ratatui::style::Modifier::BOLD),
    )));
    preview_lines.push(Line::from(""));
    preview_lines.push(Line::from("  d     - Toggle dry-run mode"));
    preview_lines.push(Line::from("  z     - Set size threshold precisely"));
    preview_lines.push(Line::from("  +/-   - Quick adjust (±5 MB)"));
    preview_lines.push(Line::from("  t     - Change target directory"));
    preview_lines.push(Line::from("  r     - Refresh/re-scan"));
    preview_lines.push(Line::from("  x     - Execute moves"));
    preview_lines.push(Line::from("  Esc   - Return to browse mode"));

    let preview_widget = Paragraph::new(preview_lines)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .title("Move Preview")
                .border_style(theme::style_border_active()),
        )
        .alignment(Alignment::Left)
        .wrap(Wrap { trim: true });

    f.render_widget(preview_widget, area);
}

fn render_input_dialog(f: &mut Frame, area: Rect, app: &App) {
    let mut lines: Vec<Line> = Vec::new();

    let title = match app.mode {
        AppMode::InputFileType => "Select File Type",
        AppMode::InputBaseDir => "Set Base Directory",
        AppMode::InputTargetDir => "Set Target Directory",
        AppMode::InputSizeThreshold => "Set Size Threshold",
        _ => "Input",
    };

    lines.push(Line::from(""));
    lines.push(Line::from(Span::styled(
        title,
        theme::style_directory().add_modifier(ratatui::style::Modifier::BOLD),
    )));
    lines.push(Line::from(""));
    lines.push(Line::from("─".repeat(60)));
    lines.push(Line::from(""));

    match app.mode {
        AppMode::InputFileType => {
            lines.push(Line::from("Select file type to filter:"));
            lines.push(Line::from(""));
            lines.push(Line::from("  1 - Image files (jpg, png, gif, etc.)"));
            lines.push(Line::from("  2 - Video files (mp4, avi, mkv, etc.)"));
            lines.push(Line::from("  3 - Text files (txt, md, log, etc.)"));
            lines.push(Line::from("  4 - Binary files (exe, bin, dll, etc.)"));
            lines.push(Line::from(""));
            lines.push(Line::from(vec![
                Span::styled("Your choice: ", theme::style_default()),
                Span::styled(&app.input_buffer, theme::style_file_match()),
            ]));
        }
        AppMode::InputBaseDir => {
            lines.push(Line::from("Enter the base directory path to scan:"));
            lines.push(Line::from("(Use absolute path or ~ for home directory)"));
            lines.push(Line::from(""));
            lines.push(Line::from(vec![
                Span::styled("Path: ", theme::style_default()),
                Span::styled(&app.input_buffer, theme::style_file_match()),
                Span::styled("_", theme::style_file_match()), // Cursor
            ]));
            lines.push(Line::from(""));

            // Show path suggestions
            if !app.path_suggestions.is_empty() {
                lines.push(Line::from(Span::styled(
                    "Suggestions (Tab to autocomplete):",
                    theme::style_file_ignored(),
                )));
                for (i, suggestion) in app.path_suggestions.iter().enumerate() {
                    let prefix = if i == 0 { "→ " } else { "  " };
                    lines.push(Line::from(Span::styled(
                        format!("{}{}", prefix, suggestion.display()),
                        if i == 0 {
                            theme::style_directory()
                        } else {
                            theme::style_file_ignored()
                        },
                    )));
                }
            }
        }
        AppMode::InputTargetDir => {
            lines.push(Line::from("Enter the target directory for moves:"));
            lines.push(Line::from("(Directory will be created if it doesn't exist)"));
            lines.push(Line::from(""));
            lines.push(Line::from(vec![
                Span::styled("Path: ", theme::style_default()),
                Span::styled(&app.input_buffer, theme::style_file_match()),
                Span::styled("_", theme::style_file_match()), // Cursor
            ]));
            lines.push(Line::from(""));

            // Show path suggestions
            if !app.path_suggestions.is_empty() {
                lines.push(Line::from(Span::styled(
                    "Suggestions (Tab to autocomplete):",
                    theme::style_file_ignored(),
                )));
                for (i, suggestion) in app.path_suggestions.iter().enumerate() {
                    let prefix = if i == 0 { "→ " } else { "  " };
                    lines.push(Line::from(Span::styled(
                        format!("{}{}", prefix, suggestion.display()),
                        if i == 0 {
                            theme::style_directory()
                        } else {
                            theme::style_file_ignored()
                        },
                    )));
                }
            }
        }
        AppMode::InputSizeThreshold => {
            lines.push(Line::from("Set the minimum file size threshold:"));
            lines.push(Line::from("(Files larger than this will be found by move scan)"));
            lines.push(Line::from(""));

            // Show current value
            if let Some(current) = app.min_size_mb {
                lines.push(Line::from(vec![
                    Span::styled("Current: ", theme::style_file_ignored()),
                    Span::styled(format!("{:.1} MB", current), theme::style_directory()),
                ]));
            }

            lines.push(Line::from(""));
            lines.push(Line::from(vec![
                Span::styled("New value (MB): ", theme::style_default()),
                Span::styled(&app.input_buffer, theme::style_file_match()),
                Span::styled("_", theme::style_file_match()), // Cursor
            ]));
            lines.push(Line::from(""));

            // Helpful presets
            lines.push(Line::from(Span::styled(
                "Quick presets:",
                theme::style_file_ignored(),
            )));
            lines.push(Line::from("  1 MB   - Small files"));
            lines.push(Line::from("  10 MB  - Medium files (default)"));
            lines.push(Line::from("  50 MB  - Large files"));
            lines.push(Line::from("  100 MB - Very large files"));
            lines.push(Line::from("  500 MB - Huge files"));
            lines.push(Line::from(""));
            lines.push(Line::from(Span::styled(
                "Valid range: 0.1 MB to 10000 MB (10 GB)",
                theme::style_file_ignored(),
            )));
        }
        _ => {}
    }

    lines.push(Line::from(""));
    lines.push(Line::from(""));
    lines.push(Line::from("─".repeat(60)));
    lines.push(Line::from(""));

    if matches!(app.mode, AppMode::InputBaseDir | AppMode::InputTargetDir) {
        lines.push(Line::from("  Tab   - Autocomplete (use first suggestion)"));
    }
    lines.push(Line::from("  Enter - Confirm"));
    lines.push(Line::from("  Esc   - Cancel"));

    let dialog = Paragraph::new(lines)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .title(title)
                .border_style(theme::style_border_active()),
        )
        .alignment(Alignment::Left);

    f.render_widget(dialog, area);
}

fn render_move_executing(f: &mut Frame, area: Rect, app: &App) {
    let mut lines: Vec<Line> = Vec::new();

    lines.push(Line::from(Span::styled(
        "EXECUTING MOVES",
        theme::style_warning().add_modifier(ratatui::style::Modifier::BOLD),
    )));
    lines.push(Line::from(""));

    // Progress bar
    let progress_percent = if app.move_total > 0 {
        (app.move_progress as f64 / app.move_total as f64 * 100.0) as usize
    } else {
        0
    };

    let bar_width = 50;
    let filled = (bar_width * app.move_progress) / app.move_total.max(1);
    let empty = bar_width - filled;

    let progress_bar = format!(
        "[{}{}] {}/{}",
        "█".repeat(filled),
        "░".repeat(empty),
        app.move_progress,
        app.move_total
    );

    lines.push(Line::from(Span::styled(
        progress_bar,
        theme::style_file_match(),
    )));
    lines.push(Line::from(format!("{}% complete", progress_percent)));
    lines.push(Line::from(""));
    lines.push(Line::from("─".repeat(60)));
    lines.push(Line::from(""));

    // Summary
    lines.push(Line::from(vec![
        Span::styled("Success: ", theme::style_default()),
        Span::styled(
            format!("{}", app.move_success_count),
            theme::style_success(),
        ),
        Span::raw("  |  "),
        Span::styled("Failed: ", theme::style_default()),
        Span::styled(
            format!("{}", app.move_failed_count),
            theme::style_error(),
        ),
    ]));
    lines.push(Line::from(""));
    lines.push(Line::from("─".repeat(60)));
    lines.push(Line::from(""));

    // Recent messages (last 15)
    lines.push(Line::from(Span::styled(
        "Operation Log:",
        theme::style_directory().add_modifier(ratatui::style::Modifier::BOLD),
    )));
    lines.push(Line::from(""));

    for msg in app.move_status_messages.iter().rev().take(15) {
        let style = if msg.starts_with("✓") {
            theme::style_success()
        } else {
            theme::style_error()
        };
        lines.push(Line::from(Span::styled(msg, style)));
    }

    lines.push(Line::from(""));
    lines.push(Line::from(""));
    lines.push(Line::from("  Press Esc to return to browse mode"));

    let widget = Paragraph::new(lines)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .title("Move Execution")
                .border_style(theme::style_border_active()),
        )
        .alignment(Alignment::Left)
        .wrap(Wrap { trim: true });

    f.render_widget(widget, area);
}

fn render_help_screen(f: &mut Frame, area: Rect) {
    let help_text = vec![
        Line::from(Span::styled(
            "KEYBOARD SHORTCUTS",
            theme::style_success().add_modifier(ratatui::style::Modifier::BOLD),
        )),
        Line::from(""),
        Line::from(Span::styled("Global:", theme::style_directory())),
        Line::from("  q or Ctrl+C  - Quit application"),
        Line::from("  h or F1      - Show this help"),
        Line::from("  Esc          - Cancel/Go back"),
        Line::from(""),
        Line::from(Span::styled("Navigation:", theme::style_directory())),
        Line::from("  ↑↓ or j/k    - Move selection up/down"),
        Line::from("  ←→ or h/l    - Collapse/expand directory"),
        Line::from("  Enter        - Toggle expand/collapse"),
        Line::from(""),
        Line::from(Span::styled("Selection:", theme::style_directory())),
        Line::from("  Space        - Toggle selection of current item"),
        Line::from("  a            - Toggle select/deselect all visible"),
        Line::from("  A (Shift+a)  - Force deselect all items"),
        Line::from(""),
        Line::from(Span::styled("Scanning:", theme::style_directory())),
        Line::from("  s            - Start scan with current filter"),
        Line::from("                 (Matches appear in green)"),
        Line::from(""),
        Line::from(Span::styled("Configuration:", theme::style_directory())),
        Line::from("  f            - Change file type filter"),
        Line::from("                 (Image, Video, Text, Binary)"),
        Line::from("  z            - Set size threshold (MB)"),
        Line::from("                 (Minimum file size for moves)"),
        Line::from("  b            - Change base directory"),
        Line::from("  t            - Set target directory for moves"),
        Line::from(""),
        Line::from(Span::styled("Move Operations:", theme::style_directory())),
        Line::from("  m            - Enter move preview mode"),
        Line::from("                 (Shows directories with large files)"),
        Line::from("  In Preview:"),
        Line::from("    d          - Toggle dry-run mode"),
        Line::from("    z          - Set size threshold precisely"),
        Line::from("    +/-        - Quick adjust size (±5 MB)"),
        Line::from("    x          - Execute moves (if dry-run OFF)"),
        Line::from(""),
        Line::from(Span::styled(
            "Press any key to close...",
            theme::style_warning(),
        )),
    ];

    let help = Paragraph::new(help_text)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .title("Help")
                .border_style(theme::style_border_active()),
        )
        .alignment(Alignment::Left)
        .wrap(Wrap { trim: true });

    f.render_widget(help, area);
}

fn render_status_bar(f: &mut Frame, area: Rect, app: &App) {
    let status_text = if let Some(msg) = &app.status_message {
        msg.clone()
    } else {
        // Build filter info
        let filter_text = if let Some(ref file_type) = app.file_type {
            match file_type {
                crate::file_types::FileType::Image => "Filter: image",
                crate::file_types::FileType::Video => "Filter: video",
                crate::file_types::FileType::Text => "Filter: text",
                crate::file_types::FileType::Binary => "Filter: binary",
            }
        } else if !app.file_extensions.is_empty() {
            "Filter: custom"
        } else {
            "Filter: none"
        };

        // Build selection info
        let selection_count = app.selected_items.len();
        let selection_text = if selection_count > 0 {
            format!(" | Selected: {} item(s)", selection_count)
        } else {
            String::new()
        };

        // Build scan results info
        let scan_text = if let Some(ref results) = app.scan_results {
            format!(" | Matches: {}", results.len())
        } else {
            String::new()
        };

        // Build size threshold info
        let size_text = if let Some(size) = app.min_size_mb {
            format!(" | Size: {:.1}MB", size)
        } else {
            String::new()
        };

        format!("{}{}{}{}", filter_text, selection_text, scan_text, size_text)
    };

    let status = Paragraph::new(status_text)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .border_style(theme::style_border()),
        )
        .alignment(Alignment::Left);

    f.render_widget(status, area);
}

fn render_help_bar(f: &mut Frame, area: Rect, app: &App) {
    let help_text = match app.mode {
        AppMode::Browse | AppMode::ScanResults => {
            "↑↓: Navigate | s: Scan | f: Filter | z: Size | b: Base | t: Target | m: Move | q: Quit"
        }
        AppMode::Help => "Esc: Close Help",
        AppMode::MovePreview => {
            "d: Dry-Run | z: Size | t: Target | r: Refresh | x: Execute | Esc: Back | q: Quit"
        }
        AppMode::MoveExecuting => {
            "Esc: Back to Browse | q: Quit"
        }
        AppMode::InputFileType | AppMode::InputBaseDir | AppMode::InputTargetDir | AppMode::InputSizeThreshold => {
            "Type your input | Enter: Confirm | Esc: Cancel"
        }
    };

    let help = Paragraph::new(help_text)
        .alignment(Alignment::Center)
        .style(theme::style_file_ignored());

    f.render_widget(help, area);
}
