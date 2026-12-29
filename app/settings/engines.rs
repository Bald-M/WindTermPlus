use serde::{Deserialize, Serialize};

/// A web search. `{q}` in the address stands for the text.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct SearchEngine {
    pub name: String,
    pub url: String,
    #[serde(flatten)]
    pub other: super::Unknown,
}

impl SearchEngine {
    pub const MAX: usize = 100;

    pub fn defaults() -> Vec<Self> {
        [
            ("Google", "https://google.com/search?q={q}"),
            ("Bing", "https://bing.com/search?q={q}"),
            ("Github", "https://github.com/search?q={q}"),
            ("Stackoverflow", "http://stackoverflow.com/search?q={q}"),
            ("Wikipedia", "https://en.wikipedia.org/wiki/{q}"),
            ("DuckDuckGo", "https://duckduckgo.com/?q={q}"),
        ]
        .map(|(name, url)| Self {
            name: name.into(),
            url: url.into(),
            other: Default::default(),
        })
        .into()
    }

    /// Only a web address may be opened, never a file or another application.
    pub fn is_valid(&self) -> bool {
        let url = self.url.trim().to_ascii_lowercase();
        !self.name.trim().is_empty()
            && (url.starts_with("https://") || url.starts_with("http://"))
            && url.contains("{q}")
            && !url.chars().any(|c| c.is_whitespace() || c.is_control())
    }

    pub fn query(&self, text: &str) -> Option<String> {
        self.is_valid().then(|| {
            let mut encoded = String::new();
            for byte in text.trim().bytes() {
                if byte.is_ascii_alphanumeric() || b"-_.~".contains(&byte) {
                    encoded.push(byte.into());
                } else {
                    encoded.push_str(&format!("%{byte:02X}"));
                }
            }
            self.url
                .trim()
                .replace("{q}", &encoded)
                .replace("{Q}", &encoded)
        })
    }
}

#[test]
fn a_query_is_encoded_and_only_web_addresses_are_accepted() {
    let engine = |url: &str| SearchEngine {
        name: "Test".into(),
        url: url.into(),
        other: Default::default(),
    };
    assert_eq!(
        engine("https://s.test/?q={q}").query(" a&b 中 ").unwrap(),
        "https://s.test/?q=a%26b%20%E4%B8%AD"
    );
    for url in [
        "file:///{q}",
        "javascript:{q}",
        "https://s.test/",
        "https://s .test/{q}",
    ] {
        assert!(engine(url).query("x").is_none(), "{url}");
    }
    assert!(SearchEngine::defaults().iter().all(SearchEngine::is_valid));
}
