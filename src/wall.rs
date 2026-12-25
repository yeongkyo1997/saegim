use crate::quote::Quote;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    Today,
    Random,
    Saved,
}

/// Identifies one request, so that an answer to an abandoned one is ignored.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ticket(u64);

#[derive(Debug, Default, PartialEq)]
enum Phase {
    #[default]
    Idle,
    Loading {
        ticket: Ticket,
        slow: bool,
    },
    Failed,
}

/// The one quote on the wall.
#[derive(Debug, Default)]
pub struct Wall {
    shown: Option<(Quote, Source)>,
    phase: Phase,
    issued: u64,
}

#[derive(Debug, PartialEq)]
pub enum Face<'a> {
    Blank,
    Waiting,
    Failed,
    Showing {
        quote: &'a Quote,
        source: Source,
        dimmed: bool,
    },
}

impl Wall {
    /// Starts a request, unless one is already running.
    pub fn ask(&mut self) -> Option<Ticket> {
        if self.is_loading() {
            return None;
        }
        self.issued += 1;
        let ticket = Ticket(self.issued);
        self.phase = Phase::Loading {
            ticket,
            slow: false,
        };
        Some(ticket)
    }

    /// Returns whether the request is still the one being waited for.
    pub fn mark_slow(&mut self, ticket: Ticket) -> bool {
        match &mut self.phase {
            Phase::Loading {
                ticket: current,
                slow,
            } if *current == ticket => {
                *slow = true;
                true
            }
            _ => false,
        }
    }

    /// Returns whether the answer was taken. A failure keeps the quote already shown.
    pub fn settle<E>(&mut self, ticket: Ticket, source: Source, result: Result<Quote, E>) -> bool {
        if !matches!(self.phase, Phase::Loading { ticket: current, .. } if current == ticket) {
            return false;
        }
        match result {
            Ok(quote) => {
                self.shown = Some((quote, source));
                self.phase = Phase::Idle;
            }
            Err(_) => self.phase = Phase::Failed,
        }
        true
    }

    /// Shows a saved quote and abandons any pending request.
    pub fn pick(&mut self, quote: Quote) {
        self.shown = Some((quote, Source::Saved));
        self.phase = Phase::Idle;
    }

    pub fn is_loading(&self) -> bool {
        matches!(self.phase, Phase::Loading { .. })
    }

    pub fn quote(&self) -> Option<&Quote> {
        self.shown.as_ref().map(|(quote, _)| quote)
    }

    pub fn face(&self) -> Face<'_> {
        if let Some((quote, source)) = &self.shown {
            return Face::Showing {
                quote,
                source: *source,
                dimmed: self.is_loading(),
            };
        }
        match self.phase {
            Phase::Loading { slow: true, .. } => Face::Waiting,
            Phase::Failed => Face::Failed,
            Phase::Idle | Phase::Loading { slow: false, .. } => Face::Blank,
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

    fn showing(quote: &Quote, source: Source, dimmed: bool) -> Face<'_> {
        Face::Showing {
            quote,
            source,
            dimmed,
        }
    }

    fn ok(message: &str) -> Result<Quote, ()> {
        Ok(quote(message))
    }

    #[test]
    fn first_request_is_blank_then_waiting_then_showing() {
        let mut wall = Wall::default();
        let ticket = wall.ask().expect("idle");
        assert_eq!(wall.face(), Face::Blank);
        assert!(wall.mark_slow(ticket));
        assert_eq!(wall.face(), Face::Waiting);
        assert!(wall.settle(ticket, Source::Today, ok("하나")));
        assert_eq!(wall.face(), showing(&quote("하나"), Source::Today, false));
    }

    #[test]
    fn only_one_request_at_a_time() {
        let mut wall = Wall::default();
        assert!(wall.ask().is_some());
        assert!(wall.ask().is_none());
    }

    #[test]
    fn a_shown_quote_dims_while_the_next_loads() {
        let mut wall = Wall::default();
        wall.pick(quote("하나"));
        wall.ask().expect("idle");
        assert_eq!(wall.face(), showing(&quote("하나"), Source::Saved, true));
    }

    #[test]
    fn failure_keeps_the_shown_quote() {
        let mut wall = Wall::default();
        wall.pick(quote("하나"));
        let ticket = wall.ask().expect("idle");
        assert!(wall.settle(ticket, Source::Random, Err(())));
        assert_eq!(wall.face(), showing(&quote("하나"), Source::Saved, false));
    }

    #[test]
    fn failure_with_nothing_shown_can_be_retried() {
        let mut wall = Wall::default();
        let ticket = wall.ask().expect("idle");
        wall.settle(ticket, Source::Today, Err(()));
        assert_eq!(wall.face(), Face::Failed);
        assert!(wall.ask().is_some());
    }

    #[test]
    fn picking_cancels_the_pending_request() {
        let mut wall = Wall::default();
        let stale = wall.ask().expect("idle");
        wall.pick(quote("고른 것"));
        assert!(!wall.mark_slow(stale));
        assert!(!wall.settle(stale, Source::Random, ok("늦은 것")));
        assert_eq!(
            wall.face(),
            showing(&quote("고른 것"), Source::Saved, false)
        );
    }

    #[test]
    fn a_stale_answer_leaves_the_newer_request_pending() {
        let mut wall = Wall::default();
        let stale = wall.ask().expect("idle");
        wall.pick(quote("고른 것"));
        wall.ask().expect("idle after pick");
        assert!(!wall.settle(stale, Source::Random, Err::<Quote, ()>(())));
        assert_eq!(wall.face(), showing(&quote("고른 것"), Source::Saved, true));
    }
}
