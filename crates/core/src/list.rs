//! The lists a person makes, and what is blocked right now.

use alloc::{string::String, vec::Vec};

use serde::{Deserialize, Serialize};

use crate::Site;
use crate::site::host;

/// Stays the same when the list gets another name.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ListId(pub u64);

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct App {
    /// The bundle ID.
    pub id: String,
    /// The name the person knows it by.
    pub name: String,
}

impl App {
    /// Whether a person means this app by what they typed.
    pub(crate) fn is(&self, text: &str) -> bool {
        is_app(text, &self.id, &self.name)
    }
}

fn is_app(text: &str, id: &str, name: &str) -> bool {
    id.eq_ignore_ascii_case(text) || same(name, text)
}

/// Names that differ only in case are the same name.
pub(crate) fn same(one: &str, other: &str) -> bool {
    one.to_lowercase() == other.to_lowercase()
}

/// The apps nobody can block: bundle ID and name.
pub const NEVER_BLOCKED: [(&str, &str); 3] = [
    ("com.apple.finder", "Finder"),
    ("com.apple.systempreferences", "System Settings"),
    ("io.github.linhvu0711.embargo", "Embargo"),
];

/// The name of the app that can't be blocked, when the text means one.
pub(crate) fn never_blocked(text: &str) -> Option<&'static str> {
    let (_, name) = NEVER_BLOCKED
        .iter()
        .find(|(id, name)| is_app(text, id, name))?;
    Some(name)
}

/// A named set of apps and sites.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct List {
    pub id: ListId,
    pub name: String,
    pub apps: Vec<App>,
    pub sites: Vec<Site>,
}

impl List {
    pub(crate) fn held(&self) -> Held {
        Held {
            sites: self.sites.iter().map(|site| site.as_str().into()).collect(),
            apps: self.apps.iter().map(|app| app.id.clone()).collect(),
        }
    }
}

/// The apps and sites that are blocked right now.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Held {
    pub sites: Vec<String>,
    /// Bundle IDs.
    pub apps: Vec<String>,
}

impl Held {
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
    use alloc::vec;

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
