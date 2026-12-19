//! logind on the system bus: what `CanSuspend`, `CanReboot` and
//! `CanPowerOff` say, and `Suspend`, `Reboot` and `PowerOff` called with
//! `interactive = false`. There is no polkit agent at a login screen, and
//! logind(5) names these calls "the primary mechanism to
//! poweroff/reboot/suspend/hibernate".
//!
//! One connection (`scoot_dbus::link` holds it across the bus coming and
//! going), no match rules, no polling. The `Can*` calls go out when the
//! connection is made and again when someone comes to the row after
//! [`STALE`]; an action call goes out when it is confirmed.
//!
//! **What shows.** `yes` and `challenge` offer the action (the design's
//! rule: a challenge is logind's to settle, and its refusal is said). `no`,
//! `na`, any other word, an error (no logind on the bus, an old one without
//! the call) and no answer yet do not.
//!
//! **What a peer can do.** On a bus without logind anything may own its name
//! and say anything. A reply that does not parse offers nothing; one that
//! never comes leaves the action busy for [`FLIGHT_TTL`], then free again.
//! An error's name is kept to [`MAX_ERROR`] bytes.

use std::time::{Duration, Instant};

use scoot_dbus::conn::{self, Conn, Event};
use scoot_dbus::link::Session;
use scoot_dbus::proto::{Reader, Writer};
use scootui::entry::PowerAction;

#[cfg(test)]
mod tests;

/// logind's name, object and interface.
pub const NAME: &str = "org.freedesktop.login1";
pub const PATH: &str = "/org/freedesktop/login1";
pub const IFACE: &str = "org.freedesktop.login1.Manager";

/// How old the `Can*` answers may be before the row asks again: inhibitors
/// come and go.
pub const STALE: Duration = Duration::from_secs(60);
/// A call unanswered this long is forgotten: its action may be asked for
/// again.
#[cfg(not(test))]
pub const FLIGHT_TTL: Duration = Duration::from_secs(30);
#[cfg(test)]
pub const FLIGHT_TTL: Duration = Duration::from_millis(300);
/// The longest error name kept, in bytes.
pub const MAX_ERROR: usize = 128;
/// Calls in flight at once: three asks and three actions.
const FLIGHTS: usize = 6;

/// The `Can*` member for `action`.
pub fn can_member(action: PowerAction) -> &'static str {
    match action {
        PowerAction::Suspend => "CanSuspend",
        PowerAction::Restart => "CanReboot",
        PowerAction::ShutDown => "CanPowerOff",
    }
}

/// The method that does `action`.
pub fn do_member(action: PowerAction) -> &'static str {
    match action {
        PowerAction::Suspend => "Suspend",
        PowerAction::Restart => "Reboot",
        PowerAction::ShutDown => "PowerOff",
    }
}

/// Whether a `Can*` answer offers the action.
pub fn offers(answer: &str) -> bool {
    matches!(answer, "yes" | "challenge")
}

/// How an action call ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Done {
    /// logind took it.
    Taken,
    /// An error, by its D-Bus name, cut to [`MAX_ERROR`].
    Refused(String),
    /// No usable answer: too large to read, or not of the expected shape.
    Unreadable,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Op {
    Can(PowerAction),
    Do(PowerAction),
}

#[derive(Debug, Clone, Copy)]
struct Flight {
    op: Op,
    sent: Instant,
}

/// The session on one connection.
pub struct Logind {
    conn: Conn,
    /// What `Can*` said, by [`PowerAction::index`]: `None` until it is
    /// answered.
    answers: [Option<bool>; 3],
    /// How each action call ended, until [`Self::take_done`].
    done: [Option<Done>; 3],
    flights: [Option<Flight>; FLIGHTS],
    asked: Option<Instant>,
}

impl Session for Logind {
    fn conn(&self) -> &Conn {
        &self.conn
    }

    fn conn_mut(&mut self) -> &mut Conn {
        &mut self.conn
    }
}

impl Logind {
    /// The session on a fresh connection, its `Can*` calls already out.
    pub fn start(conn: Conn) -> Self {
        let mut logind = Self {
            conn,
            answers: [None; 3],
            done: [None, None, None],
            flights: [None; FLIGHTS],
            asked: None,
        };
        logind.ask(Instant::now());
        logind
    }

    /// Whether logind offers `action`: `None` until it has said.
    pub fn answer(&self, action: PowerAction) -> Option<bool> {
        self.answers.get(action.index()).copied().flatten()
    }

    /// Asks the `Can*` calls not already out.
    pub fn ask(&mut self, now: Instant) {
        self.reap(now);
        for action in PowerAction::ALL {
            if !self.in_flight(Op::Can(action), now) {
                self.issue(Op::Can(action), can_member(action), "", &[], now);
            }
        }
        self.asked = Some(now);
    }

    /// Asks again when the answers are older than [`STALE`].
    pub fn ask_if_stale(&mut self, now: Instant) {
        if self
            .asked
            .is_none_or(|at| now.saturating_duration_since(at) > STALE)
        {
            self.ask(now);
        }
    }

    /// Calls `action`'s method, `interactive = false`. `false` when it
    /// could not be sent (the connection refused it), or one is already out.
    pub fn perform(&mut self, action: PowerAction, now: Instant) -> bool {
        self.reap(now);
        if self.in_flight(Op::Do(action), now) {
            return false;
        }
        let mut body = Writer::new();
        body.boolean(false);
        let Some(body) = body.take_body() else {
            return false;
        };
        self.issue(Op::Do(action), do_member(action), "b", &body, now)
    }

    /// Whether `action`'s call is out and not yet past [`FLIGHT_TTL`].
    pub fn busy(&self, action: PowerAction, now: Instant) -> bool {
        self.in_flight(Op::Do(action), now)
    }

    /// How `action`'s last call ended, once.
    pub fn take_done(&mut self, action: PowerAction) -> Option<Done> {
        self.done.get_mut(action.index())?.take()
    }

    /// One bus event. Whether an answer or an ending came of it.
    pub fn apply(&mut self, event: Event) -> bool {
        match event {
            Event::Reply {
                token,
                signature,
                body,
            } => self.on_reply(token, &signature, &body),
            Event::CallError { token, name } => {
                let name = cut(&name);
                self.on_end(token, Err(name))
            }
            Event::Dropped { token } => self.on_end(token, Err(String::new())),
            // Nothing here is served and no signal is asked for.
            Event::Signal { .. } | Event::MethodCall { .. } => false,
        }
    }

    fn on_reply(&mut self, token: u64, signature: &str, body: &[u8]) -> bool {
        let Some(flight) = self.take_flight(token) else {
            return false;
        };
        match flight.op {
            Op::Can(action) => {
                let offered = read_can(signature, body).is_some_and(offers);
                self.set_answer(action, offered)
            }
            Op::Do(action) => {
                let done = if signature.is_empty() && body.is_empty() {
                    Done::Taken
                } else {
                    Done::Unreadable
                };
                self.set_done(action, done)
            }
        }
    }

    /// An error (`Ok` never comes here) or a reply too large to read
    /// (an empty name).
    fn on_end(&mut self, token: u64, error: Result<(), String>) -> bool {
        let Some(flight) = self.take_flight(token) else {
            return false;
        };
        let name = error.err().unwrap_or_default();
        match flight.op {
            Op::Can(action) => self.set_answer(action, false),
            Op::Do(action) => {
                let done = if name.is_empty() {
                    Done::Unreadable
                } else {
                    Done::Refused(name)
                };
                self.set_done(action, done)
            }
        }
    }

    fn set_answer(&mut self, action: PowerAction, offered: bool) -> bool {
        match self.answers.get_mut(action.index()) {
            Some(slot) => {
                let changed = *slot != Some(offered);
                *slot = Some(offered);
                changed
            }
            None => false,
        }
    }

    fn set_done(&mut self, action: PowerAction, done: Done) -> bool {
        match self.done.get_mut(action.index()) {
            Some(slot) => {
                *slot = Some(done);
                true
            }
            None => false,
        }
    }

    fn in_flight(&self, op: Op, now: Instant) -> bool {
        self.flights.iter().flatten().any(|flight| {
            flight.op == op && now.saturating_duration_since(flight.sent) < FLIGHT_TTL
        })
    }

    /// Forgets the calls past [`FLIGHT_TTL`], here and in the connection.
    fn reap(&mut self, now: Instant) {
        let _ = self.conn.expire(FLIGHT_TTL);
        for slot in &mut self.flights {
            // `>`, as `Conn::expire` drops the call: a slot is never reused
            // for a new call while the connection could still match a
            // reply to its old token.
            if slot.is_some_and(|flight| now.saturating_duration_since(flight.sent) > FLIGHT_TTL) {
                *slot = None;
            }
        }
    }

    fn issue(&mut self, op: Op, member: &str, sig: &str, body: &[u8], now: Instant) -> bool {
        let Some(slot) = self.flights.iter().position(Option::is_none) else {
            return false;
        };
        let sent = self
            .conn
            .call(NAME, PATH, IFACE, member, sig, body, 0, slot as u64)
            .is_ok();
        if sent && let Some(place) = self.flights.get_mut(slot) {
            *place = Some(Flight { op, sent: now });
        }
        sent
    }

    fn take_flight(&mut self, token: u64) -> Option<Flight> {
        if token == conn::DROPPED_UNKNOWN {
            return None;
        }
        self.flights.get_mut(usize::try_from(token).ok()?)?.take()
    }
}

/// A `Can*` answer: one string and nothing after it.
fn read_can<'a>(signature: &str, body: &'a [u8]) -> Option<&'a str> {
    if signature != "s" {
        return None;
    }
    let mut reader = Reader::le(body);
    let answer = reader.str().ok()?;
    reader.exhausted().then_some(answer)
}

/// An error's name, bounded and cleaned for a log line.
fn cut(name: &str) -> String {
    name.chars()
        .filter(|c| !c.is_control())
        .scan(0usize, |len, c| {
            *len += c.len_utf8();
            (*len <= MAX_ERROR).then_some(c)
        })
        .collect()
}
