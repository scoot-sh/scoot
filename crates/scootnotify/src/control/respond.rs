//! What the daemon answers to each control request.
//!
//! Every request is answered at once, from the daemon's state: `list`
//! reads the live set, `history` the ring, `dnd` reads or steers the
//! mode, `restore` re-shows the newest entry, `dismiss` and `invoke`
//! close and invoke as a click would (emitting the bus signals too),
//! `subscribe` dedicates the connection to events, `reload` re-reads
//! the config file and the look layer and live-applies them, and
//! `version` is what it sounds like.
//!
//! A refused `reload` changes nothing: the file is re-read and fully
//! validated before the running config is touched, and a refused look
//! fragment never reaches the cards. The popup half of a successful
//! reload (re-theme, re-layout) is recorded in [`Responder::applied`]
//! for the daemon loop, which owns the popup.

use std::path::{Path, PathBuf};
use std::time::Instant;

use scoot_dbus::conn::Conn;

use super::protocol::{
    CenterOp, ClearWhat, DndMode, PROTOCOL_VERSION, ReloadScope, Reply, Request, ScheduleView,
    write_reply,
};
use super::{Handler, Kinds, MAX_SUBSCRIBERS};
use crate::bus::server::Server;
use crate::center::Center;
use crate::config::{self, Config};
use crate::look::{self, Look};
use crate::model::dnd::Dnd;
use crate::model::store::EntryError;
use crate::popup::Popup;

/// What a successful reload applied: the config for the popup to lay out
/// from (`None` for a scoped reload, which never touches it), the look to
/// re-theme to, and the warnings to log. The store half is already
/// applied; the daemon loop applies this half before its next draw, so
/// cards on screen keep their ids, clocks and hover.
pub struct AppliedReload {
    pub config: Option<Config>,
    pub look: Look,
    pub notes: Vec<String>,
}

/// The request handler for one round of the poll loop.
pub struct Responder<'a> {
    /// Set by a successful `reload`: the popup half, for the loop.
    pub applied: Option<AppliedReload>,
    server: &'a mut Server,
    /// The bus connection: dismissals and invocations emit their
    /// `NotificationClosed` and `ActionInvoked` signals on it, as clicks
    /// do.
    bus: &'a mut Conn,
    /// The config file a plain `reload` re-reads.
    config_path: &'a PathBuf,
    /// The look state's directory a reload reads the layer from (`None`
    /// is no layer, as at startup).
    look_state: Option<PathBuf>,
    now: Instant,
    now_ms: u64,
    /// How many connections are subscribed now, for the cap.
    subscribers: usize,
    /// The notification center (`None` headless: `center` is refused).
    center: Option<&'a mut Center>,
    /// The card stack (`None` headless: `stack` is refused).
    popup: Option<&'a Popup>,
    /// Set by a `subscribe` just handled: what the connection now carries.
    subscription: Option<Kinds>,
}

impl<'a> Responder<'a> {
    pub fn new(
        server: &'a mut Server,
        bus: &'a mut Conn,
        config_path: &'a PathBuf,
        look_state: Option<&Path>,
        now: Instant,
        now_ms: u64,
        subscribers: usize,
    ) -> Self {
        Self {
            applied: None,
            server,
            bus,
            config_path,
            look_state: look_state.map(Path::to_path_buf),
            now,
            now_ms,
            subscribers,
            subscription: None,
            center: None,
            popup: None,
        }
    }

    /// Serves `center` requests through `center`.
    pub fn with_center(mut self, center: Option<&'a mut Center>) -> Self {
        self.center = center;
        self
    }

    /// Serves `stack` requests through `popup`.
    pub fn with_stack(mut self, popup: Option<&'a Popup>) -> Self {
        self.popup = popup;
        self
    }
}

impl Handler for Responder<'_> {
    fn take_subscription(&mut self) -> Option<Kinds> {
        self.subscription.take()
    }

    fn handle(&mut self, line: &[u8], out: &mut Vec<u8>) {
        let reply;
        let request = match super::protocol::parse(line) {
            Ok(request) => request,
            Err(error) => {
                write_reply(out, &Reply::Error { message: &error });
                return;
            }
        };
        match request {
            Request::List => {
                // One windows query for the whole reply (none with origins
                // off or no cards), each card's source picked from it.
                let windows = self.server.scoot_windows();
                let notifications = self
                    .server
                    .store()
                    .ordered()
                    .iter()
                    .map(|note| {
                        let output = self.server.store().output_for(note);
                        let names = [note.desktop_entry.as_str(), note.app_name.as_str()];
                        let source = windows.as_deref().and_then(|windows| {
                            crate::origin::source_in(windows, &note.origin, &names)
                        });
                        super::protocol::view(note, self.now, self.now_ms, output, source)
                    })
                    .collect();
                reply = Reply::Notifications { notifications };
                write_reply(out, &reply);
            }
            Request::History => {
                let history = self
                    .server
                    .store()
                    .history()
                    .iter()
                    .map(super::protocol::history_view)
                    .collect();
                reply = Reply::History { history };
                write_reply(out, &reply);
            }
            Request::Dnd { mode } => {
                let current = self.server.dnd();
                match mode {
                    None => {}
                    Some(DndMode::On) => {
                        self.server.choose_dnd(Dnd::On, self.now_ms);
                    }
                    Some(DndMode::Off) => {
                        self.server.choose_dnd(Dnd::Off, self.now_ms);
                    }
                    Some(DndMode::Toggle) => {
                        self.server.choose_dnd(current.flipped(), self.now_ms);
                    }
                }
                let status = self.server.dnd_status();
                reply = Reply::Dnd {
                    dnd: self.server.dnd().name(),
                    source: status.source.name(),
                    until: status
                        .until
                        .map(|secs| u64::try_from(secs).unwrap_or(0).saturating_mul(1000)),
                    schedule: self.server.quiet().schedule().map(ScheduleView::of),
                };
                write_reply(out, &reply);
            }
            Request::Restore { entry } => {
                match self.server.restore_and_signal(self.bus, entry, self.now_ms) {
                    Some(id) => write_reply(out, &Reply::Restored { id }),
                    None => match entry {
                        Some(key) => write_reply(
                            out,
                            &Reply::Error {
                                message: &format_args!("unknown history entry {key}"),
                            },
                        ),
                        None => write_reply(
                            out,
                            &Reply::Error {
                                message: &"history is empty: nothing to restore",
                            },
                        ),
                    },
                }
            }
            Request::InvokeEntry { entry, action } => {
                match self
                    .server
                    .invoke_entry_and_signal(self.bus, entry, &action, None)
                {
                    Ok(id) => write_reply(out, &Reply::Invoked { id }),
                    Err(EntryError::Unknown) => write_reply(
                        out,
                        &Reply::Error {
                            message: &format_args!("unknown history entry {entry}"),
                        },
                    ),
                    Err(EntryError::Closed) => write_reply(
                        out,
                        &Reply::Error {
                            message: &format_args!(
                                "history entry {entry} is closed: its id was invalidated by \
                                 NotificationClosed, so no action reaches the app (restore it instead)"
                            ),
                        },
                    ),
                    Err(EntryError::NoAction) => write_reply(
                        out,
                        &Reply::Error {
                            message: &format_args!(
                                "history entry {entry} has no action `{action}`"
                            ),
                        },
                    ),
                }
            }
            Request::Clear(what) => {
                let count = match what {
                    ClearWhat::Entry(key) => {
                        if self.server.clear_entry_and_signal(self.bus, key) {
                            1
                        } else {
                            write_reply(
                                out,
                                &Reply::Error {
                                    message: &format_args!("unknown history entry {key}"),
                                },
                            );
                            return;
                        }
                    }
                    ClearWhat::App(app) => self.server.clear_app_and_signal(self.bus, &app),
                    ClearWhat::All => self.server.clear_history_and_signal(self.bus),
                };
                write_reply(out, &Reply::Cleared { count });
            }
            Request::Center {
                op,
                edge,
                output,
                bell,
            } => {
                let Some(center) = self.center.as_deref_mut() else {
                    write_reply(
                        out,
                        &Reply::Error {
                            message: &"the notification center needs a compositor: this daemon runs headless",
                        },
                    );
                    return;
                };
                let done = match op {
                    None => Ok(()),
                    Some(CenterOp::Open) => center.open(edge, output.as_deref(), bell).map(drop),
                    Some(CenterOp::Close) => {
                        center.close();
                        Ok(())
                    }
                    Some(CenterOp::Toggle) => {
                        center.toggle(edge, output.as_deref(), bell).map(drop)
                    }
                };
                match done {
                    Ok(()) => write_reply(out, &Reply::Center(Box::new(center.view()))),
                    Err(message) => write_reply(out, &Reply::Error { message: &message }),
                }
            }
            Request::Dismiss { id, all } => match (id, all) {
                // Both an id and `all`: the id wins (`all` ignored). The
                // CLI refuses this combination, so only a raw socket sends it.
                (Some(id), _) => match self.server.dismiss_and_signal(self.bus, id) {
                    true => write_reply(out, &Reply::Ok { scope: None }),
                    false => write_reply(
                        out,
                        &Reply::Error {
                            message: &format_args!("unknown notification id {id}"),
                        },
                    ),
                },
                (None, true) => {
                    self.server.dismiss_all_and_signal(self.bus);
                    write_reply(out, &Reply::Ok { scope: None });
                }
                // Unreachable: the parser refuses a `dismiss` with neither
                // an id nor `"all":true`. A loud error, not a panic, if it
                // ever happens.
                (None, false) => write_reply(
                    out,
                    &Reply::Error {
                        message: &"dismiss needs an id or `\"all\":true`",
                    },
                ),
            },
            Request::Go { id } => {
                let target =
                    id.or_else(|| self.server.store().ordered().last().map(|note| note.id));
                match target {
                    Some(id) if self.server.go_and_signal(self.bus, id, None) => {
                        write_reply(out, &Reply::Ok { scope: None });
                    }
                    Some(id) => write_reply(
                        out,
                        &Reply::Error {
                            message: &format_args!("unknown notification id {id}"),
                        },
                    ),
                    None => write_reply(
                        out,
                        &Reply::Error {
                            message: &"no notification to go to",
                        },
                    ),
                }
            }
            Request::Invoke { id, action } => {
                if self.server.invoke_and_signal(self.bus, id, &action, None) {
                    write_reply(out, &Reply::Ok { scope: None });
                } else if self.server.store().get(id).is_none() {
                    write_reply(
                        out,
                        &Reply::Error {
                            message: &format_args!("unknown notification id {id}"),
                        },
                    );
                } else {
                    write_reply(
                        out,
                        &Reply::Error {
                            message: &format_args!("notification {id} has no action `{action}`"),
                        },
                    );
                }
            }
            Request::Reload { scope } => match scope {
                None => match self.reload() {
                    Ok(()) => write_reply(out, &Reply::Ok { scope: None }),
                    Err(message) => write_reply(out, &Reply::Error { message: &message }),
                },
                Some(ReloadScope::Look) => match self.reload_scoped() {
                    Ok(()) => write_reply(
                        out,
                        &Reply::Ok {
                            scope: Some(ReloadScope::Look.name()),
                        },
                    ),
                    Err(message) => write_reply(out, &Reply::Error { message: &message }),
                },
            },
            Request::Subscribe { events } => {
                if self.subscribers >= MAX_SUBSCRIBERS {
                    write_reply(
                        out,
                        &Reply::Error {
                            message: &format_args!(
                                "at most {MAX_SUBSCRIBERS} connections may be subscribed at once"
                            ),
                        },
                    );
                } else {
                    write_reply(
                        out,
                        &Reply::Subscribed {
                            events: events.iter().map(|kind| kind.name()).collect(),
                        },
                    );
                    self.subscription = Some(Kinds::of(
                        &events.iter().map(|kind| *kind as u8).collect::<Vec<_>>(),
                    ));
                    self.subscribers += 1;
                }
            }
            Request::Stack => match self.popup {
                Some(popup) => write_reply(out, &Reply::Stack(Box::new(popup.view()))),
                None => write_reply(
                    out,
                    &Reply::Error {
                        message: &"the card stack needs a compositor: this daemon runs headless",
                    },
                ),
            },
            Request::Version => {
                reply = Reply::Version {
                    protocol: PROTOCOL_VERSION,
                    version: env!("CARGO_PKG_VERSION"),
                };
                write_reply(out, &reply);
            }
        }
    }
}

impl Responder<'_> {
    /// Re-reads the config file and the look layer, and live-applies
    /// them. `Err` is the reply, and the running daemon stands exactly as
    /// it was: the store moves only after both halves validate.
    fn reload(&mut self) -> Result<(), String> {
        // The running gap, kept when scoot does not answer this reload.
        let last = self.server.store().config().layout_gap;
        let config = read_or_defaults(self.config_path, last)?;
        // A file with `look = false` themes with the built-ins; flipping
        // it back on re-reads the layer on the next reload.
        let (mut look, mut notes) = if config.look {
            reload_layer_applied(self.look_state.as_deref())?
        } else {
            (Look::default(), Vec::new())
        };
        look::apply_user(&mut look, &config, self.config_path, &mut notes);
        self.server.store_mut().set_config(config.clone());
        // Cards on screen keep their ids, clocks and hover: the loop
        // re-themes and re-lays-out under them.
        self.applied = Some(AppliedReload {
            config: Some(config),
            look,
            notes: std::mem::take(&mut notes),
        });
        Ok(())
    }

    /// Re-reads only the look layer: the look-scoped reload. The user
    /// file is never touched, so pending edits wait for a plain reload.
    /// `Err` is the reply, and the running daemon stands exactly as it
    /// was.
    fn reload_scoped(&mut self) -> Result<(), String> {
        let config = self.server.store().config();
        if !config.look {
            // `look = false`: the layer is off by the user's choice, so
            // there is nothing to refuse. The receipt is the same ok
            // (a swap must not report a failure for a daemon that is
            // behaving as configured); the cards keep the built-ins.
            let mut look = Look::default();
            let mut notes = vec![String::from(
                "look = false in the config: the look layer is not applied",
            )];
            look::apply_user(&mut look, config, self.config_path, &mut notes);
            self.applied = Some(AppliedReload {
                config: None,
                look,
                notes,
            });
            return Ok(());
        }
        // The look swapped under the running file: the user's tables, held
        // by the running config, still win over the new look.
        let (mut look, mut notes) = match look::reload_layer(self.look_state.as_deref())? {
            Some((look, notes)) => (look, notes),
            None => {
                return Err(String::from(
                    "no look layer is configured, refusing the look-scoped reload",
                ));
            }
        };
        look::apply_user(&mut look, config, self.config_path, &mut notes);
        self.applied = Some(AppliedReload {
            config: None,
            look,
            notes,
        });
        Ok(())
    }
}

/// Re-reads the look layer for a plain reload: a missing layer is the
/// built-in defaults with a note (as at startup), a refused fragment
/// keeps the last good look.
fn reload_layer_applied(state: Option<&Path>) -> Result<(Look, Vec<String>), String> {
    match look::reload_layer(state)? {
        Some((look, notes)) => Ok((look, notes)),
        None => Ok((
            Look::default(),
            vec![String::from("no look layer: built-in defaults apply")],
        )),
    }
}

/// Reads the config file, or the defaults when it is missing (as at
/// startup): `Err` only for a present-but-bad file.
fn read_or_defaults(path: &PathBuf, last_gap: u32) -> Result<Config, String> {
    let config = match std::fs::read(path) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Config::default(),
        Err(error) => return Err(format!("cannot read {}: {error}", path.display())),
        Ok(bytes) => config::parse(&bytes)?,
    };
    // The gap may have changed since start-up: asked again, keeping the
    // running one when scoot does not answer.
    Ok(config.follow_gap(Some(last_gap)))
}
