//! The lists a person makes, and what is blocked right now.

use alloc::{string::String, vec, vec::Vec};

use serde::{Deserialize, Serialize};

use crate::Site;
use crate::site::host;

/// Stays the same when the list gets another name.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ListId(pub(crate) u64);

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct App {
    /// The bundle ID.
    pub id: String,
    /// The name the person knows it by.
    pub name: String,
}

/// A named set of apps and sites.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct List {
    pub id: ListId,
    pub name: String,
    pub apps: Vec<App>,
    pub sites: Vec<Site>,
}

/// The apps and sites that are blocked right now.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Held {
    pub sites: Vec<String>,
    /// Bundle IDs.
    pub apps: Vec<String>,
}

impl Held {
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

    /// The listed site that covers this address.
    pub fn site(&self, address: &str) -> Option<&str> {
        let host = host(address)?;
        let covers = |site: &&String| {
            let site = site.as_str();
            host == site
                || host
                    .strip_suffix(site)
                    .is_some_and(|name| name.ends_with('.'))
        };
        self.sites.iter().find(covers).map(String::as_str)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blocks_the_site_and_its_subdomains_only() {
        // Given
        let list = Held {
            sites: vec!["youtube.com".into()],
            apps: vec![],
        };
        let blocked = Some("youtube.com");
        let table = [
            ("https://youtube.com/", blocked),
            ("https://www.youtube.com/watch?v=1", blocked),
            ("http://M.YouTube.com:443/", blocked),
            ("https://user@youtube.com./x", blocked),
            ("view-source:https://www.youtube.com/", blocked),
            ("https://youtube.com?x", blocked),
            ("https://youtube.com\\x", blocked),
            ("https://notyoutube.com/", None),
            ("https://youtube.com.example.com/", None),
            ("https://example.com/?u=https://youtube.com/", None),
            ("https://youtube.com@example.com/", None),
            ("about:blank", None),
            ("", None),
        ];
        for (address, expected) in table {
            // When
            let site = list.site(address);
            // Then
            assert_eq!(site, expected, "{address}");
        }
    }
}
