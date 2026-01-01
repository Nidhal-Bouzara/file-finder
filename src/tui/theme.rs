use ratatui::style::{Color, Modifier, Style};

// Color scheme
pub const COLOR_SELECTED_BG: Color = Color::Blue;
pub const COLOR_SELECTED_FG: Color = Color::White;
pub const COLOR_DIRECTORY: Color = Color::Cyan;
pub const COLOR_FILE_MATCH: Color = Color::Green;
pub const COLOR_FILE_IGNORED: Color = Color::DarkGray;
pub const COLOR_LARGE_FILE: Color = Color::Yellow;
pub const COLOR_ERROR: Color = Color::Red;
pub const COLOR_SUCCESS: Color = Color::Green;
pub const COLOR_BORDER: Color = Color::Gray;
pub const COLOR_BORDER_ACTIVE: Color = Color::White;
pub const COLOR_WARNING: Color = Color::Yellow;

// Styles
pub fn style_default() -> Style {
    Style::default()
}

pub fn style_selected() -> Style {
    Style::default()
        .bg(COLOR_SELECTED_BG)
        .fg(COLOR_SELECTED_FG)
}

pub fn style_directory() -> Style {
    Style::default()
        .fg(COLOR_DIRECTORY)
        .add_modifier(Modifier::BOLD)
}

pub fn style_file_match() -> Style {
    Style::default().fg(COLOR_FILE_MATCH)
}

pub fn style_file_ignored() -> Style {
    Style::default().fg(COLOR_FILE_IGNORED)
}

pub fn style_large_file() -> Style {
    Style::default().fg(COLOR_LARGE_FILE)
}

pub fn style_error() -> Style {
    Style::default().fg(COLOR_ERROR)
}

pub fn style_success() -> Style {
    Style::default().fg(COLOR_SUCCESS)
}

pub fn style_border() -> Style {
    Style::default().fg(COLOR_BORDER)
}

pub fn style_border_active() -> Style {
    Style::default().fg(COLOR_BORDER_ACTIVE)
}

pub fn style_warning() -> Style {
    Style::default().fg(COLOR_WARNING)
}
