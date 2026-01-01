pub enum FileType {
    Text,
    Binary,
    Image,
    Video,
}

impl FileType {
    pub fn extensions(&self) -> Vec<&str> {
        match self {
            FileType::Text => vec!["txt", "md", "log", "json", "xml", "csv"],
            FileType::Binary => vec!["bin", "exe", "dll", "so"],
            FileType::Image => vec!["jpg", "jpeg", "png", "gif", "bmp", "svg", "webp"],
            FileType::Video => vec!["mp4", "avi", "mkv", "mov", "wmv", "flv", "webm"],
        }
    }

    pub fn from_string(s: &str) -> Option<Self> {
        match s.to_lowercase().as_str() {
            "text" => Some(FileType::Text),
            "binary" => Some(FileType::Binary),
            "image" => Some(FileType::Image),
            "video" => Some(FileType::Video),
            _ => None,
        }
    }
}
