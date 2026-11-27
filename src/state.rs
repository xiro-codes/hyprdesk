use std::path::PathBuf;

#[derive(Clone)]
pub struct ClipboardState {
    pub path: Option<PathBuf>,
    pub is_cut: bool,
}
