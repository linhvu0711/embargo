//! A site, from what a person types or from a page's address.

use alloc::string::String;
use core::fmt;
use core::str::FromStr;

use serde::{Deserialize, Serialize};

use crate::Refusal;

/// A site that can be blocked, such as `youtube.com`. It covers every site
/// under it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "String")]
pub struct Site(String);

impl Site {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for Site {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl FromStr for Site {
    type Err = Refusal;

    /// Takes a site or a whole link, and keeps only the site.
    fn from_str(text: &str) -> Result<Self, Refusal> {
        let typed = text.trim();
        let rest = typed.split_once("://").map_or(typed, |(_, rest)| rest);
        let host = host_of(rest);
        let mut site = host.as_str();
        while let Some(shorter) = site.strip_prefix("www.").filter(|site| site.contains('.')) {
            site = shorter;
        }
        if is_name(site) {
            Ok(Self(site.into()))
        } else {
            Err(Refusal::NotASite(host))
        }
    }
}

impl TryFrom<String> for Site {
    type Error = Refusal;

    fn try_from(text: String) -> Result<Self, Refusal> {
        text.parse()
    }
}

/// Two labels or more. The last one has a letter, so `1.2.3.4` is no site.
fn is_name(site: &str) -> bool {
    let is_label = |label: &str| {
        (1..=63).contains(&label.len())
            && !label.starts_with('-')
            && !label.ends_with('-')
            && label
                .bytes()
                .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
    };
    site.split('.').all(is_label)
        && site
            .rsplit_once('.')
            .is_some_and(|(_, last)| last.bytes().any(|byte| byte.is_ascii_lowercase()))
}

/// The host of a page, in lower case. A browser shows the source of a page
/// under an address with `view-source:` in front.
pub(crate) fn host(address: &str) -> Option<String> {
    let (_, rest) = address.split_once("://")?;
    Some(host_of(rest))
}

/// `rest` is what follows `://`. A browser reads `\` as `/`.
fn host_of(rest: &str) -> String {
    let end = rest.find(['/', '?', '#', '\\']).unwrap_or(rest.len());
    let host = &rest[..end];
    let host = host.rsplit_once('@').map_or(host, |(_, host)| host);
    let host = host.split_once(':').map_or(host, |(host, _)| host);
    host.trim_end_matches('.').to_ascii_lowercase()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_only_the_site_of_what_a_person_types() {
        // Given
        let table = [
            ("youtube.com", Ok("youtube.com")),
            (" YouTube.com ", Ok("youtube.com")),
            ("www.youtube.com", Ok("youtube.com")),
            ("https://www.youtube.com/watch?v=1", Ok("youtube.com")),
            ("youtube.com/shorts", Ok("youtube.com")),
            ("m.youtube.com:443", Ok("m.youtube.com")),
            ("www.www.youtube.com", Ok("youtube.com")),
            ("www.com", Ok("www.com")),
            ("youtube", Err("youtube")),
            ("you tube.com", Err("you tube.com")),
            ("-a.com", Err("-a.com")),
            ("1.2.3.4", Err("1.2.3.4")),
            ("", Err("")),
            // The rest of a link can hold a secret, so no error repeats it.
            ("https://me:pw@localhost/a?token=b", Err("localhost")),
        ];
        for (text, expected) in table {
            // When
            let site = text.parse::<Site>();
            // Then
            let expected = expected
                .map(|site| Site(site.into()))
                .map_err(|site| Refusal::NotASite(site.into()));
            assert_eq!(site, expected, "{text}");
        }
    }
}
