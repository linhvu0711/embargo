//! What is on the blocklist, and whether an app or a page is on it.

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

/// The host in lower case. A browser reads `\` as `/`, and shows the source
/// of a page under an address with `view-source:` in front.
fn host(address: &str) -> Option<String> {
    let (_, rest) = address.split_once("://")?;
    let end = rest.find(['/', '?', '#', '\\']).unwrap_or(rest.len());
    let host = rest[..end].rsplit('@').next()?;
    let host = host.split(':').next()?;
    Some(host.trim_end_matches('.').to_ascii_lowercase())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blocks_the_site_and_its_subdomains_only() {
        // Given
        let list = Blocklist {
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
