//! Update check. The public downloads repository keeps one small file with the
//! latest version of every Tarkov.space app; the website reads the same file.

use std::time::Duration;

const VERSIONS_URL: &str =
    "https://raw.githubusercontent.com/andre-lobo/Tarkov.Space_Downloads/main/versions.json";
const RELEASE_PAGE: &str =
    "https://github.com/andre-lobo/Tarkov.Space_Downloads/releases/tag/tools-v";

#[derive(Clone, PartialEq)]
pub enum Status {
    Idle,
    Checking,
    UpToDate,
    /// Version that can be downloaded.
    Available(String),
    Error,
}

/// Blocking: call it from a background thread.
pub fn check() -> Status {
    let text = ureq::get(VERSIONS_URL)
        .set("User-Agent", "TarkovSpace-Tools")
        .timeout(Duration::from_secs(10))
        .call()
        .ok()
        .and_then(|r| r.into_string().ok());
    match text.as_deref().and_then(latest_tools) {
        Some(latest) if is_newer(&latest, env!("CARGO_PKG_VERSION")) => Status::Available(latest),
        Some(_) => Status::UpToDate,
        None => Status::Error,
    }
}

pub fn release_page(version: &str) -> String {
    format!("{RELEASE_PAGE}{version}")
}

/// `{ "tools": { "version": "1.1.0", ... } }`. Only digits and dots are accepted,
/// because the version becomes part of a link.
fn latest_tools(json: &str) -> Option<String> {
    let tools = &json[json.find("\"tools\"")?..];
    let object = &tools[tools.find('{')?..];
    let object = &object[..object.find('}')?];
    let value = object[object.find("\"version\"")? + 9..].split('"').nth(1)?;
    parse(value).map(|_| value.to_string())
}

fn parse(version: &str) -> Option<[u32; 3]> {
    let mut parts = version.split('.').map(|p| p.parse::<u32>().ok());
    let parsed = [parts.next()??, parts.next()??, parts.next()??];
    parts.next().is_none().then_some(parsed)
}

fn is_newer(latest: &str, mine: &str) -> bool {
    matches!((parse(latest), parse(mine)), (Some(a), Some(b)) if a > b)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_tools_version_and_not_the_other_app() {
        let json = r#"{ "desktop": { "version": "0.1.10" }, "tools": { "file": "a.exe", "version": "1.2.3" } }"#;
        assert_eq!(latest_tools(json).as_deref(), Some("1.2.3"));
        let reversed = r#"{"tools":{"version":"1.2.3"},"desktop":{"version":"0.1.10"}}"#;
        assert_eq!(latest_tools(reversed).as_deref(), Some("1.2.3"));
    }

    #[test]
    fn refuses_anything_that_is_not_a_version() {
        for bad in ["", "404: Not Found", r#"{"tools":{}, "desktop":{"version":"9.9.9"}}"#,
            r#"{"tools":{"version":"1.2/../x"}}"#, r#"{"tools":{"version":"1.2"}}"#] {
            assert_eq!(latest_tools(bad), None, "{bad}");
        }
    }

    #[test]
    fn compares_numbers_and_not_text() {
        assert!(is_newer("1.10.0", "1.9.9"));
        assert!(!is_newer("1.1.0", "1.1.0"));
        assert!(!is_newer("1.0.9", "1.1.0"));
    }
}
