//! The agent's view of the service connection and of lost events: what the tray icon, the menu
//! status and the degraded notices show. Platform-independent; every call takes `now_ms`.
//!
//! - Not connected (at start, after a disconnect, a protocol error, a pipe whose owner is not the
//!   service) is degraded, never silent: degraded icon at once, and a notice card once the outage
//!   has lasted [`DOWN_GRACE_MS`]. The notice goes away when the service is back.
//! - Lost events (`EventsLost`, `Dropped`, or the agent's own full queue) keep the icon degraded
//!   for [`LOSS_WINDOW_MS`] and queue one notice with the time of the latest loss.
//! - A different service instance after a reconnect means the service restarted (F-21).
use std::collections::VecDeque;

/// How long the service may be unreachable before the notice card appears.
pub const DOWN_GRACE_MS: u64 = 10_000;
/// How long the icon stays degraded after the latest loss.
pub const LOSS_WINDOW_MS: u64 = 5 * 60_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Link {
    /// No Hello yet since the agent started.
    Connecting,
    Up,
    Down,
}

/// A degraded-state notice card (design section 3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Notice {
    ServiceDown,
    /// Events lost; local time of the latest loss.
    Lost {
        minute: u16,
    },
    /// The settings file could not be read: defaults in use, the file kept (AGT-02).
    Settings,
}

/// The tray icon (ART-01).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    Active,
    Muted,
    Degraded,
}

/// The menu's status line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Summary {
    Connecting,
    Unavailable,
    Missing { minute: u16 },
    Muted,
    Monitoring,
}

#[derive(Debug)]
pub struct Status {
    link: Link,
    down_since: u64,
    down_noticed: bool,
    instance: Option<u64>,
    loss: Option<(u64, u16)>,
    notices: VecDeque<Notice>,
}

impl Status {
    pub fn new(now_ms: u64) -> Self {
        Self {
            link: Link::Connecting,
            down_since: now_ms,
            down_noticed: false,
            instance: None,
            loss: None,
            notices: VecDeque::new(),
        }
    }

    /// The service's Hello. True if it is another instance than before: the service restarted.
    pub fn connected(&mut self, instance: u64) -> bool {
        self.link = Link::Up;
        self.down_noticed = false;
        self.notices.retain(|n| *n != Notice::ServiceDown);
        let restarted = self.instance.is_some_and(|i| i != instance);
        self.instance = Some(instance);
        restarted
    }

    /// The connection failed or ended.
    pub fn disconnected(&mut self, now_ms: u64) {
        if self.link == Link::Up {
            self.link = Link::Down;
            self.down_since = now_ms;
        }
    }

    /// Events were lost at `now_ms` (local time `minute`).
    pub fn lost(&mut self, now_ms: u64, minute: u16) {
        self.loss = Some((now_ms, minute));
        let n = Notice::Lost { minute };
        match self
            .notices
            .iter_mut()
            .find(|n| matches!(n, Notice::Lost { .. }))
        {
            Some(old) => *old = n,
            None => self.notices.push_back(n),
        }
    }

    /// The settings file was unreadable at start: one notice, after any service notice.
    pub fn settings_unreadable(&mut self) {
        if !self.notices.contains(&Notice::Settings) {
            self.notices.push_back(Notice::Settings);
        }
    }

    /// Time passed: queues the service notice once an outage outlasts the grace period.
    pub fn tick(&mut self, now_ms: u64) {
        if self.link != Link::Up
            && !self.down_noticed
            && now_ms.saturating_sub(self.down_since) >= DOWN_GRACE_MS
        {
            self.down_noticed = true;
            self.notices.push_front(Notice::ServiceDown);
        }
    }

    /// When [`Status::tick`] or the icon next needs a look, if ever.
    pub fn next_check(&self, now_ms: u64) -> Option<u64> {
        let grace = (self.link != Link::Up && !self.down_noticed)
            .then(|| self.down_since.saturating_add(DOWN_GRACE_MS));
        let loss = self
            .loss
            .map(|(t, _)| t.saturating_add(LOSS_WINDOW_MS))
            .filter(|&t| t > now_ms);
        [grace, loss].into_iter().flatten().min()
    }

    pub fn notice(&self) -> Option<Notice> {
        self.notices.front().copied()
    }

    pub fn dismiss_notice(&mut self) {
        self.notices.pop_front();
    }

    fn recent_loss(&self, now_ms: u64) -> Option<u16> {
        self.loss
            .filter(|(t, _)| now_ms.saturating_sub(*t) < LOSS_WINDOW_MS)
            .map(|(_, m)| m)
    }

    pub fn summary(&self, now_ms: u64, global_mute: bool) -> Summary {
        match (self.link, self.recent_loss(now_ms)) {
            (Link::Connecting, _) => Summary::Connecting,
            (Link::Down, _) => Summary::Unavailable,
            (Link::Up, Some(minute)) => Summary::Missing { minute },
            (Link::Up, None) if global_mute => Summary::Muted,
            (Link::Up, None) => Summary::Monitoring,
        }
    }

    pub fn icon(&self, now_ms: u64, global_mute: bool) -> Icon {
        match self.summary(now_ms, global_mute) {
            Summary::Connecting | Summary::Unavailable | Summary::Missing { .. } => Icon::Degraded,
            Summary::Muted => Icon::Muted,
            Summary::Monitoring => Icon::Active,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn not_connected_is_degraded_from_the_start() {
        let s = Status::new(0);
        assert_eq!(s.icon(0, false), Icon::Degraded);
        assert_eq!(s.summary(0, false), Summary::Connecting);
        assert_eq!(s.notice(), None);
        assert_eq!(s.next_check(0), Some(DOWN_GRACE_MS));
    }

    #[test]
    fn outage_notice_after_grace_once_and_cleared_on_reconnect() {
        let mut s = Status::new(0);
        s.tick(DOWN_GRACE_MS - 1);
        assert_eq!(s.notice(), None);
        s.tick(DOWN_GRACE_MS);
        assert_eq!(s.notice(), Some(Notice::ServiceDown));
        s.dismiss_notice();
        s.tick(DOWN_GRACE_MS * 5);
        assert_eq!(s.notice(), None, "once per outage");
        assert!(!s.connected(7));
        assert_eq!(s.icon(1, false), Icon::Active);

        s.disconnected(100_000);
        assert_eq!(s.summary(100_001, false), Summary::Unavailable);
        assert_eq!(
            s.icon(100_001, true),
            Icon::Degraded,
            "mute never hides an outage"
        );
        s.tick(100_000 + DOWN_GRACE_MS);
        assert_eq!(s.notice(), Some(Notice::ServiceDown));
        assert!(!s.connected(7));
        assert_eq!(s.notice(), None, "service back: notice gone");
    }

    #[test]
    fn short_outage_has_no_notice() {
        let mut s = Status::new(0);
        s.connected(1);
        s.disconnected(1_000);
        s.tick(1_000 + DOWN_GRACE_MS - 1);
        s.connected(1);
        s.tick(1_000 + DOWN_GRACE_MS * 2);
        assert_eq!(s.notice(), None);
    }

    #[test]
    fn new_instance_is_a_restart() {
        let mut s = Status::new(0);
        assert!(!s.connected(1), "first hello");
        s.disconnected(5);
        assert!(!s.connected(1), "same service");
        s.disconnected(6);
        assert!(s.connected(2), "service restarted");
    }

    #[test]
    fn loss_degrades_for_a_window_with_one_notice() {
        let mut s = Status::new(0);
        s.connected(1);
        s.lost(1_000, 600);
        s.lost(2_000, 601);
        assert_eq!(s.notice(), Some(Notice::Lost { minute: 601 }));
        s.dismiss_notice();
        assert_eq!(s.notice(), None);
        assert_eq!(s.summary(2_001, true), Summary::Missing { minute: 601 });
        assert_eq!(s.icon(2_000 + LOSS_WINDOW_MS - 1, false), Icon::Degraded);
        assert_eq!(s.next_check(2_001), Some(2_000 + LOSS_WINDOW_MS));
        assert_eq!(s.icon(2_000 + LOSS_WINDOW_MS, false), Icon::Active);
        assert_eq!(s.icon(2_000 + LOSS_WINDOW_MS, true), Icon::Muted);
        assert_eq!(s.next_check(2_000 + LOSS_WINDOW_MS), None);
    }

    #[test]
    fn outage_notice_comes_first() {
        let mut s = Status::new(0);
        s.lost(1, 0);
        s.tick(DOWN_GRACE_MS);
        assert_eq!(s.notice(), Some(Notice::ServiceDown));
        s.dismiss_notice();
        assert_eq!(s.notice(), Some(Notice::Lost { minute: 0 }));
    }

    #[test]
    fn settings_notice_once_and_never_degrades() {
        let mut s = Status::new(0);
        s.connected(1);
        s.settings_unreadable();
        s.settings_unreadable();
        assert_eq!(s.notice(), Some(Notice::Settings));
        assert_eq!(s.icon(1, false), Icon::Active);
        s.dismiss_notice();
        assert_eq!(s.notice(), None);
    }
}
