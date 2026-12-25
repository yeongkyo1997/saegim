use serde::Serialize;

use crate::quote::Quote;

/// The quotes a visitor kept, newest first.
#[derive(Clone, Debug, Default, Serialize)]
#[serde(transparent)]
pub struct Saved(Vec<Quote>);

/// A removed quote and where it was, for undo.
#[derive(Clone, Debug)]
pub struct Removed {
    quote: Quote,
    at: usize,
}

impl Saved {
    /// Reads stored JSON. A broken entry is dropped without losing the others.
    pub fn parse(json: &str) -> Self {
        let entries: Vec<serde_json::Value> = serde_json::from_str(json).unwrap_or_default();
        let mut saved = Self::default();
        for quote in entries
            .into_iter()
            .filter_map(|entry| serde_json::from_value::<Quote>(entry).ok())
        {
            if !saved.contains(&quote) {
                saved.0.push(quote);
            }
        }
        saved
    }

    pub fn quotes(&self) -> &[Quote] {
        &self.0
    }

    pub fn contains(&self, quote: &Quote) -> bool {
        self.0.contains(quote)
    }

    pub fn toggle(&mut self, quote: &Quote) {
        if self.remove(quote).is_none() {
            self.0.insert(0, quote.clone());
        }
    }

    pub fn remove(&mut self, quote: &Quote) -> Option<Removed> {
        let at = self.0.iter().position(|kept| kept == quote)?;
        Some(Removed {
            quote: self.0.remove(at),
            at,
        })
    }

    pub fn restore(&mut self, removed: Removed) {
        if !self.contains(&removed.quote) {
            self.0.insert(removed.at.min(self.0.len()), removed.quote);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn quote(message: &str) -> Quote {
        Quote {
            author: "저자".into(),
            author_profile: String::new(),
            message: message.into(),
        }
    }

    fn saved(messages: &[&str]) -> Saved {
        let mut saved = Saved::default();
        for message in messages.iter().rev() {
            saved.toggle(&quote(message));
        }
        saved
    }

    fn messages(saved: &Saved) -> Vec<&str> {
        saved.quotes().iter().map(|q| q.message.as_str()).collect()
    }

    #[test]
    fn toggle_adds_to_the_front_and_removes() {
        let mut list = saved(&["가"]);
        list.toggle(&quote("나"));
        assert_eq!(messages(&list), ["나", "가"]);
        assert!(list.contains(&quote("나")));
        list.toggle(&quote("나"));
        assert_eq!(messages(&list), ["가"]);
    }

    #[test]
    fn restore_puts_it_back_where_it_was() {
        let mut list = saved(&["가", "나", "다"]);
        let removed = list.remove(&quote("나")).expect("present");
        list.restore(removed);
        assert_eq!(messages(&list), ["가", "나", "다"]);
    }

    #[test]
    fn restore_keeps_quotes_saved_meanwhile() {
        let mut list = saved(&["가", "나"]);
        let removed = list.remove(&quote("나")).expect("present");
        list.toggle(&quote("새"));
        list.restore(removed);
        assert_eq!(messages(&list), ["새", "나", "가"]);
    }

    #[test]
    fn restore_does_not_duplicate() {
        let mut list = saved(&["가", "나"]);
        let removed = list.remove(&quote("가")).expect("present");
        list.toggle(&quote("가"));
        list.restore(removed);
        assert_eq!(messages(&list), ["가", "나"]);
    }

    #[test]
    fn restore_after_the_list_shrank() {
        let mut list = saved(&["가", "나", "다"]);
        let removed = list.remove(&quote("다")).expect("present");
        list.toggle(&quote("가"));
        list.toggle(&quote("나"));
        list.restore(removed);
        assert_eq!(messages(&list), ["다"]);
    }

    #[test]
    fn reads_what_the_draft_stored_and_survives_corruption() {
        let json = r#"[{"author":"a","authorProfile":"p","message":"m"},{"author":"b"},7]"#;
        assert_eq!(messages(&Saved::parse(json)), ["m"]);
        for broken in ["", "{", "null", r#"{"a":1}"#] {
            assert!(Saved::parse(broken).quotes().is_empty());
        }
    }

    #[test]
    fn stores_a_plain_array() {
        assert_eq!(
            serde_json::to_string(&saved(&["m"])).expect("serializes"),
            r#"[{"author":"저자","authorProfile":"","message":"m"}]"#
        );
    }
}
