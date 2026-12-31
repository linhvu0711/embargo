use alloc::{string::String, vec, vec::Vec};

/// The apps and sites that are blocked.
#[derive(Clone, Debug)]
pub struct Blocklist {
    pub sites: Vec<String>,
    pub apps: Vec<String>,
}

impl Blocklist {
    /// Stands in for the person's own lists until #3 brings them.
    pub fn fixed() -> Self {
        Self {
            sites: vec!["youtube.com".into()],
            apps: vec!["com.apple.calculator".into()],
        }
    }

    pub fn blocks_app(&self, bundle_id: &str) -> bool {
        self.apps.iter().any(|app| app == bundle_id)
    }
}
