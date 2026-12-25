use serde::{Deserialize, Serialize};

/// The same JSON as the API response and the values already in localStorage.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(try_from = "Unchecked")]
pub struct Quote {
    pub author: String,
    #[serde(rename = "authorProfile")]
    pub author_profile: String,
    pub message: String,
}

/// The API has no id, so a quote is its author and message.
impl PartialEq for Quote {
    fn eq(&self, other: &Self) -> bool {
        self.author == other.author && self.message == other.message
    }
}

impl Eq for Quote {}

#[derive(Deserialize)]
struct Unchecked {
    author: String,
    #[serde(rename = "authorProfile", default)]
    author_profile: Option<String>,
    message: String,
}

impl TryFrom<Unchecked> for Quote {
    type Error = &'static str;

    fn try_from(raw: Unchecked) -> Result<Self, Self::Error> {
        if raw.author.is_empty() || raw.message.is_empty() {
            return Err("author and message must not be empty");
        }
        Ok(Self {
            author: raw.author,
            author_profile: raw.author_profile.unwrap_or_default(),
            message: raw.message,
        })
    }
}

impl Quote {
    pub fn share_text(&self) -> String {
        format!("{}\n{}", self.message, self.author)
    }
}

/// Picks the type size of a sentence on the wall.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LengthClass {
    S,
    M,
    L,
    Xl,
}

impl LengthClass {
    pub fn of(text: &str) -> Self {
        match text.encode_utf16().count() {
            0..=16 => Self::S,
            17..=34 => Self::M,
            35..=54 => Self::L,
            _ => Self::Xl,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::S => "s",
            Self::M => "m",
            Self::L => "l",
            Self::Xl => "xl",
        }
    }
}

/// Joins a percent sign to the Korean particle after it so a line cannot break between them.
pub fn display_text(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        out.push(c);
        if c == '%' && matches!(chars.peek(), Some('가'..='힣')) {
            out.push('\u{2060}');
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(json: &str) -> Option<Quote> {
        serde_json::from_str(json).ok()
    }

    #[test]
    fn reads_and_writes_the_api_shape() {
        let json = r#"{"author":"안창호","authorProfile":"교육자","message":"힘"}"#;
        let quote = parse(json).expect("valid quote");
        assert_eq!(quote.author_profile, "교육자");
        assert_eq!(serde_json::to_string(&quote).expect("serializes"), json);
    }

    #[test]
    fn rejects_a_response_without_author_or_message() {
        assert!(parse(r#"{"author":"","message":"힘"}"#).is_none());
        assert!(parse(r#"{"author":"안창호","message":""}"#).is_none());
        assert!(parse(r#"{"author":"안창호"}"#).is_none());
    }

    #[test]
    fn accepts_a_missing_or_null_profile() {
        for json in [
            r#"{"author":"a","message":"m"}"#,
            r#"{"author":"a","authorProfile":null,"message":"m"}"#,
        ] {
            assert_eq!(parse(json).expect("valid quote").author_profile, "");
        }
    }

    #[test]
    fn identity_ignores_the_profile() {
        let a = parse(r#"{"author":"a","authorProfile":"x","message":"m"}"#);
        let b = parse(r#"{"author":"a","authorProfile":"y","message":"m"}"#);
        let c = parse(r#"{"author":"a","authorProfile":"x","message":"n"}"#);
        assert_eq!(a, b);
        assert_ne!(a, c);
    }

    #[test]
    fn length_class_boundaries() {
        let class = |n| LengthClass::of(&"가".repeat(n)).as_str();
        assert_eq!([class(16), class(17)], ["s", "m"]);
        assert_eq!([class(34), class(35)], ["m", "l"]);
        assert_eq!([class(54), class(55)], ["l", "xl"]);
    }

    #[test]
    fn length_counts_utf16_units() {
        assert_eq!(LengthClass::of(&"😀".repeat(9)), LengthClass::M);
    }

    #[test]
    fn share_text_is_message_then_author() {
        let quote = parse(r#"{"author":"정주영","message":"이봐, 해봤어?"}"#).expect("valid quote");
        assert_eq!(quote.share_text(), "이봐, 해봤어?\n정주영");
    }

    #[test]
    fn joins_percent_only_to_a_hangul_syllable() {
        assert_eq!(display_text("99%의 노력"), "99%\u{2060}의 노력");
        assert_eq!(display_text("100% 그리고 5%."), "100% 그리고 5%.");
    }
}
