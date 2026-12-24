//! A value that lives in Google Cloud, with every state it can be in.

use crate::CloudError;

/// Every remote value on screen is one of these, so no view can forget a state.
#[derive(Debug, Clone, PartialEq, Default)]
pub enum Remote<T> {
    #[default]
    Idle,
    Loading,
    Ready(T),
    /// Loading again while the previous value stays usable.
    Refreshing(T),
    /// Failed. The previous value is kept when there was one.
    Failed(CloudError, Option<T>),
}

impl<T> Remote<T> {
    /// The newest value there is, also while refreshing or after a failed refresh.
    pub fn value(&self) -> Option<&T> {
        match self {
            Remote::Ready(v) | Remote::Refreshing(v) | Remote::Failed(_, Some(v)) => Some(v),
            _ => None,
        }
    }

    pub fn value_mut(&mut self) -> Option<&mut T> {
        match self {
            Remote::Ready(v) | Remote::Refreshing(v) | Remote::Failed(_, Some(v)) => Some(v),
            _ => None,
        }
    }

    pub fn error(&self) -> Option<&CloudError> {
        match self {
            Remote::Failed(e, _) => Some(e),
            _ => None,
        }
    }

    /// The same state without its value, to draw what is around the value.
    pub fn hollow(&self) -> Remote<()> {
        match self {
            Remote::Idle => Remote::Idle,
            Remote::Loading => Remote::Loading,
            Remote::Ready(_) => Remote::Ready(()),
            Remote::Refreshing(_) => Remote::Refreshing(()),
            Remote::Failed(e, old) => Remote::Failed(e.clone(), old.as_ref().map(|_| ())),
        }
    }

    pub fn is_busy(&self) -> bool {
        matches!(self, Remote::Loading | Remote::Refreshing(_))
    }

    pub fn is_idle(&self) -> bool {
        matches!(self, Remote::Idle)
    }

    /// Marks the start of a request, keeping the current value.
    pub fn begin(&mut self) {
        *self = match std::mem::take(self) {
            Remote::Ready(v) | Remote::Refreshing(v) | Remote::Failed(_, Some(v)) => Remote::Refreshing(v),
            _ => Remote::Loading,
        };
    }

    /// Stores the outcome of a request. A failure keeps the previous value.
    pub fn finish(&mut self, result: Result<T, CloudError>) {
        *self = match (result, std::mem::take(self)) {
            (Ok(v), _) => Remote::Ready(v),
            (Err(e), Remote::Ready(v) | Remote::Refreshing(v) | Remote::Failed(_, Some(v))) => {
                Remote::Failed(e, Some(v))
            }
            (Err(e), _) => Remote::Failed(e, None),
        };
    }

    /// Stops waiting, as if the request had never started.
    pub fn cancel(&mut self) {
        *self = match std::mem::take(self) {
            Remote::Loading => Remote::Idle,
            Remote::Refreshing(v) => Remote::Ready(v),
            other => other,
        };
    }
}

/// Identifies one request, so its answer can be matched to the newest question.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Ticket(u64);

/// Hands out tickets. Only the newest is current.
#[derive(Debug, Clone, Default)]
pub struct Tickets(u64);

impl Tickets {
    pub fn issue(&mut self) -> Ticket {
        self.0 += 1;
        Ticket(self.0)
    }

    pub fn is_current(&self, ticket: Ticket) -> bool {
        self.0 == ticket.0
    }

    pub fn issued(&self) -> u64 {
        self.0
    }

    /// Makes every issued ticket stale.
    pub fn revoke(&mut self) {
        self.0 += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ErrorKind;

    fn failure() -> CloudError {
        CloudError::new(ErrorKind::Offline, "")
    }

    #[test]
    fn refresh_keeps_the_previous_value() {
        let mut r = Remote::Idle;
        r.begin();
        assert_eq!(r, Remote::Loading);
        r.finish(Ok(1));
        r.begin();
        assert_eq!(r, Remote::Refreshing(1));
        assert_eq!(r.value(), Some(&1));
        r.finish(Err(failure()));
        assert_eq!(r.value(), Some(&1));
        assert!(r.error().is_some());
    }

    #[test]
    fn a_first_failure_is_not_an_empty_value() {
        let mut r: Remote<Vec<u8>> = Remote::Idle;
        r.begin();
        r.finish(Err(failure()));
        assert_eq!(r.value(), None);
        assert!(r.error().is_some());
    }

    #[test]
    fn cancelling_returns_to_the_state_before() {
        let mut r = Remote::Ready(3);
        r.begin();
        r.cancel();
        assert_eq!(r, Remote::Ready(3));
        let mut r: Remote<u8> = Remote::Loading;
        r.cancel();
        assert_eq!(r, Remote::Idle);
    }

    #[test]
    fn only_the_newest_ticket_is_current() {
        let mut t = Tickets::default();
        let first = t.issue();
        let second = t.issue();
        assert!(!t.is_current(first));
        assert!(t.is_current(second));
        t.revoke();
        assert!(!t.is_current(second));
    }
}
