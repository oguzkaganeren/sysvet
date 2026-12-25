use crate::checks::run_cmd;
use crate::model::{Category, CheckResult, Severity};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewsItem {
    pub title: String,
    pub pub_date: String,
    pub link: String,
}

/// Fetches the latest Arch Linux news RSS feed and flags recent manual intervention notices.
pub fn check_arch_news() -> CheckResult {
    let Some(out) = run_cmd(
        "curl",
        &["-fsSL", "--max-time", "6", "https://archlinux.org/feeds/news/"],
    ) else {
        return CheckResult::new(
            "arch.news",
            Category::Packages,
            Severity::Info,
            "Arch News check unavailable",
            "curl is not installed",
        );
    };

    if !out.success || out.stdout.trim().is_empty() {
        return CheckResult::new(
            "arch.news",
            Category::Packages,
            Severity::Info,
            "Could not reach archlinux.org news feed",
            "System may be offline or network access is restricted",
        );
    }

    let items = parse_rss_items(&out.stdout);
    if items.is_empty() {
        return CheckResult::new(
            "arch.news",
            Category::Packages,
            Severity::Info,
            "No Arch News entries parsed",
            "Feed returned no recognizable items",
        );
    }

    let recent: Vec<&NewsItem> = items.iter().take(5).collect();
    let attention: Vec<&&NewsItem> = recent
        .iter()
        .filter(|item| is_manual_intervention_headline(&item.title))
        .collect();

    let details = recent
        .iter()
        .map(|i| format!("• [{}] {}\n  {}", short_date(&i.pub_date), i.title, i.link))
        .collect::<Vec<_>>()
        .join("\n");

    if !attention.is_empty() {
        let headlines = attention
            .iter()
            .take(2)
            .map(|i| i.title.as_str())
            .collect::<Vec<_>>()
            .join(" | ");
        CheckResult::new(
            "arch.news",
            Category::Packages,
            Severity::Warn,
            format!("{} recent Arch News notice(s) may require manual action", attention.len()),
            headlines,
        )
        .with_details(details)
        .with_fix(
            "Read the latest Arch Linux news before running your next pacman -Syu.",
            Some("xdg-open https://archlinux.org/news/"),
        )
    } else {
        CheckResult::new(
            "arch.news",
            Category::Packages,
            Severity::Pass,
            "No recent manual-intervention Arch News alerts",
            format!("Latest: {}", recent[0].title),
        )
        .with_details(details)
    }
}

pub fn parse_rss_items(xml: &str) -> Vec<NewsItem> {
    let mut items = Vec::new();
    let mut rest = xml;
    while let Some(start) = rest.find("<item>") {
        let after_start = &rest[start + 6..];
        let Some(end) = after_start.find("</item>") else {
            break;
        };
        let block = &after_start[..end];
        let title = extract_tag(block, "title").unwrap_or_default();
        let pub_date = extract_tag(block, "pubDate").unwrap_or_default();
        let link = extract_tag(block, "link").unwrap_or_default();
        if !title.is_empty() {
            items.push(NewsItem {
                title: decode_xml_entities(&title),
                pub_date,
                link,
            });
        }
        rest = &after_start[end + 7..];
    }
    items
}

fn extract_tag(block: &str, tag: &str) -> Option<String> {
    let open = format!("<{tag}>");
    let close = format!("</{tag}>");
    let start = block.find(&open)? + open.len();
    let end = block[start..].find(&close)? + start;
    Some(block[start..end].trim().to_string())
}

fn decode_xml_entities(s: &str) -> String {
    s.replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
}

fn is_manual_intervention_headline(title: &str) -> bool {
    let low = title.to_lowercase();
    low.contains("manual intervention")
        || low.contains("requires manual")
        || low.contains("action required")
        || low.contains("breaking")
        || low.contains("migration")
}

fn short_date(pub_date: &str) -> &str {
    // Example: "Thu, 24 Dec 2026 12:00:00 +0000" -> "24 Dec 2026"
    let parts: Vec<&str> = pub_date.split_whitespace().collect();
    if parts.len() >= 4 {
        let start = pub_date.find(parts[1]).unwrap_or(0);
        let end = pub_date[start..]
            .find(parts[3])
            .map(|p| start + p + parts[3].len())
            .unwrap_or(pub_date.len());
        &pub_date[start..end]
    } else {
        pub_date
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_arch_rss_and_detects_manual_intervention() {
        let xml = r#"
<rss><channel>
  <item>
    <title>linux-firmware &amp; nvidia update requires manual intervention</title>
    <link>https://archlinux.org/news/test/</link>
    <pubDate>Thu, 24 Dec 2026 12:00:00 +0000</pubDate>
  </item>
</channel></rss>
"#;
        let items = parse_rss_items(xml);
        assert_eq!(items.len(), 1);
        assert_eq!(
            items[0].title,
            "linux-firmware & nvidia update requires manual intervention"
        );
        assert!(is_manual_intervention_headline(&items[0].title));
    }
}
