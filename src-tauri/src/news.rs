//! What is new in 霧宿：追放: the mod's latest releases on GitHub, for the news card on the main
//! page. Release notes are written Chinese first, then `---` and the same in English; the card
//! shows the Chinese part. Quiet on every failure: no answer simply shows no news.

use crate::net;
use serde::{Deserialize, Serialize};

/// The mod's repository.
const REPO: &str = "keeiv/mistinn-exile";
/// Every release page the window may open starts with this.
pub const PAGE_PREFIX: &str = "https://github.com/keeiv/mistinn-exile/releases/tag/";
/// How many releases the card shows.
const SHOWN: usize = 3;
/// The longest release note kept, in characters.
const MAX_NOTES: usize = 4000;
/// How long the request may take before it is given up quietly.
const TIMEOUT: std::time::Duration = std::time::Duration::from_secs(10);

/// One release of the mod as the news card shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Item {
    /// The mod version, such as `0.1.14`.
    pub version: String,
    pub title: String,
    /// When it came out, as GitHub writes it (ISO 8601).
    pub published: String,
    /// The Chinese part of the release notes, as Markdown text.
    pub notes: String,
    /// The release's page on GitHub.
    pub url: String,
}

/// A release as GitHub's API describes it, as far as the news card reads it.
#[derive(Debug, Deserialize)]
struct Release {
    tag_name: String,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    published_at: Option<String>,
    #[serde(default)]
    body: Option<String>,
    html_url: String,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
}

/// Whether `url` is the page of one of the mod's releases, and nothing else.
pub fn is_release_page(url: &str) -> bool {
    url.strip_prefix(PAGE_PREFIX)
        .is_some_and(|tag| !tag.is_empty() && tag.len() <= 40 && tag.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'-'))
}

/// The part of release notes before the first `---` line, cut to a readable length.
fn first_language(body: &str) -> String {
    let body = body.replace("\r\n", "\n");
    let head = body.split("\n---\n").next().unwrap_or_default().trim();
    if head.chars().count() > MAX_NOTES {
        head.chars().take(MAX_NOTES).collect::<String>() + "…"
    } else {
        head.to_string()
    }
}

/// The news card's releases from GitHub's answer: published ones only, newest first.
fn items(releases: Vec<Release>) -> Vec<Item> {
    releases
        .into_iter()
        .filter(|r| !r.draft && !r.prerelease && is_release_page(&r.html_url))
        .take(SHOWN)
        .map(|r| Item {
            version: r.tag_name.trim_start_matches('v').to_string(),
            title: r.name.unwrap_or_else(|| r.tag_name.clone()),
            published: r.published_at.unwrap_or_default(),
            notes: first_language(r.body.as_deref().unwrap_or_default()),
            url: r.html_url,
        })
        .collect()
}

/// The mod's latest releases; empty when GitHub cannot be reached.
pub async fn fetch() -> Vec<Item> {
    let url = format!("https://api.github.com/repos/{REPO}/releases?per_page=10");
    let Ok(response) = net::client()
        .get(&url)
        .header("Accept", "application/vnd.github+json")
        .timeout(TIMEOUT)
        .send()
        .await
    else {
        return vec![];
    };
    if !response.status().is_success() {
        return vec![];
    }
    response.json::<Vec<Release>>().await.map_or_default(items)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_mods_release_pages_open() {
        assert!(is_release_page("https://github.com/keeiv/mistinn-exile/releases/tag/v0.1.14"));
        for bad in [
            "https://github.com/keeiv/mistinn-exile/releases/tag/",
            "https://github.com/keeiv/mistinn-exile/releases/tag/v1/../../x",
            "https://github.com/keeiv/mistinn-exile/releases/tag/v1?x=1",
            "https://example.com/keeiv/mistinn-exile/releases/tag/v1",
            "file:///C:/Windows",
        ] {
            assert!(!is_release_page(bad), "{bad}");
        }
    }

    #[test]
    fn notes_keep_the_chinese_part() {
        assert_eq!(
            first_language("## 中文\r\n\r\n- 一\r\n\r\n---\r\n\r\n## English"),
            "## 中文\n\n- 一"
        );
        assert_eq!(first_language("only one"), "only one");
    }

    #[test]
    fn drafts_and_other_pages_are_left_out() {
        let release = |tag: &str, draft: bool, url: &str| Release {
            tag_name: tag.into(),
            name: None,
            published_at: None,
            body: None,
            html_url: url.into(),
            draft,
            prerelease: false,
        };
        let list = items(vec![
            release("v0.2.0", true, "https://github.com/keeiv/mistinn-exile/releases/tag/v0.2.0"),
            release("v0.1.9", false, "https://evil.example/tag/v0.1.9"),
            release("v0.1.8", false, "https://github.com/keeiv/mistinn-exile/releases/tag/v0.1.8"),
        ]);
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].version, "0.1.8");
        assert_eq!(list[0].title, "v0.1.8");
    }
}
