//! What the daemon answers to each control request.
//!
//! Every request is answered at once, from the daemon's state: `query`
//! and `layout` read what is drawn (`agent`), `invoke` runs an action as a
//! click would, `subscribe` dedicates the connection to events (`events`),
//! `reload` re-reads the
//! config file and live-applies it, `version` and `kill` are what they
//! sound like, and `set` goes to the module (only `push` takes one).
//!
//! A reload whose only differences are style (the theme, the `[bar]` style
//! keys, the font) takes a fast path: every module keeps running with its
//! state, an open popup or tooltip is restyled to the new style (remade or
//! closed where it cannot be), and every output only repaints. Anything
//! else restarts the modules as at start-up — as does a style-only reload
//! while any module is left out as unavailable, so the retry is not lost.
//!
//! A refused `reload` changes nothing: the file is re-read and fully
//! validated before anything is touched, and the font and the modules are
//! started before the running ones are swapped out.

use std::path::PathBuf;
use std::time::Instant;

use scoot_rt::fade::Fade;
use wayland_client::{Connection, QueueHandle};

use super::Content;
use super::agent;
use super::wayland::State;
use crate::cli::Given;
use crate::config::Config;
use crate::control::protocol::{PROTOCOL_VERSION, ReloadScope, Reply, Request, write_reply};
use crate::control::{Handler, Kinds, MAX_SUBSCRIBERS};
use crate::font;
use crate::look::LookState;
use crate::modules::{self, Placed, Update, View};
use crate::policy::Placement;
use crate::print::warn;

/// The request handler for one round of the poll loop.
pub struct Responder<'a> {
    /// Set by `kill`: the poll loop stops after this round.
    pub stop: bool,
    state: &'a mut State,
    conn: &'a Connection,
    qh: &'a QueueHandle<State>,
    /// The config file a `reload` re-reads.
    file: Option<&'a PathBuf>,
    /// The daemon flags, overlaid onto every reload as at start-up.
    given: &'a Given,
    /// The config the running bar was started or last reloaded with,
    /// post-flags: what a `reload` compares against to find the style-only
    /// fast path. Updated only by a successful reload.
    last: &'a mut Config,
    /// Whether the running bar's last module start left any module out as
    /// unavailable: while set, even a style-only reload takes the full path
    /// and retries it. Set at start-up and by every full reload, never by
    /// the fast path (which starts nothing).
    left_out: &'a mut bool,
    /// The look layer's snapshot: a plain reload refreshes it, a scoped
    /// one merges under it.
    look: &'a mut LookState,
    /// One view, reused for every module on every output a `query` asks
    /// about, so a query allocates nothing past the reply itself.
    view: View,
    /// How many connections are subscribed now, for the cap.
    subscribers: usize,
    /// Set by a `subscribe` just handled: what the connection now carries.
    subscription: Option<Kinds>,
}

impl<'a> Responder<'a> {
    #[allow(clippy::too_many_arguments)] // The loop's one handler wiring: every reload input in one place.
    pub fn new(
        state: &'a mut State,
        conn: &'a Connection,
        qh: &'a QueueHandle<State>,
        file: Option<&'a PathBuf>,
        given: &'a Given,
        subscribers: usize,
        last: &'a mut Config,
        left_out: &'a mut bool,
        look: &'a mut LookState,
    ) -> Self {
        Self {
            stop: false,
            state,
            conn,
            qh,
            file,
            given,
            last,
            left_out,
            look,
            view: View::default(),
            subscribers,
            subscription: None,
        }
    }
}

impl Handler for Responder<'_> {
    fn take_subscription(&mut self) -> Option<Kinds> {
        self.subscription.take()
    }

    fn handle(&mut self, line: &[u8], out: &mut Vec<u8>) {
        let reply;
        let request = match crate::control::protocol::parse(line) {
            Ok(request) => request,
            Err(error) => {
                write_reply(out, &Reply::Error { message: &error });
                return;
            }
        };
        match request {
            Request::Query { id } => {
                if let Err(message) = agent::write_query(
                    out,
                    &self.state.content.modules,
                    &self.state.outputs,
                    &mut self.view,
                    id.as_deref(),
                ) {
                    write_reply(out, &Reply::Error { message: &message });
                }
            }
            Request::Layout => agent::write_layout(out, self.state),
            Request::Invoke {
                id,
                action,
                arg,
                output,
            } => match agent::invoke(
                self.state,
                &id,
                &action,
                arg,
                output.as_deref(),
                #[cfg(feature = "popup")]
                self.qh,
            ) {
                Ok(()) => write_reply(out, &Reply::Ok { scope: None }),
                Err(message) => write_reply(out, &Reply::Error { message: &message }),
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
            Request::Version => {
                reply = Reply::Version {
                    protocol: PROTOCOL_VERSION,
                    version: scoot_version::VERSION,
                };
                write_reply(out, &reply);
            }
            Request::Reload { scope } => match scope {
                None => match self.reload() {
                    Ok(()) => write_reply(out, &Reply::Ok { scope: None }),
                    Err(message) => write_reply(out, &Reply::Error { message: &message }),
                },
                Some(ReloadScope::Look) => match self.reload_scoped(None) {
                    Ok(()) => write_reply(
                        out,
                        &Reply::Ok {
                            scope: Some(ReloadScope::Look.name()),
                        },
                    ),
                    Err(message) => write_reply(out, &Reply::Error { message: &message }),
                },
            },
            // The same scoped reload under its own verb (see
            // [`Request::ReloadLook`]): kept beside the `scope` form so a
            // client speaking either is answered the same way.
            Request::ReloadLook { fade } => match self.reload_scoped(fade) {
                Ok(()) => write_reply(
                    out,
                    &Reply::Ok {
                        scope: Some(ReloadScope::Look.name()),
                    },
                ),
                Err(message) => write_reply(out, &Reply::Error { message: &message }),
            },
            Request::Hide | Request::Show | Request::Toggle => {
                // Only the flag: the loop makes or destroys the surfaces
                // once the turn's requests are all served, so a burst of
                // toggles is one change.
                self.state.hidden = match request {
                    Request::Hide => true,
                    Request::Show => false,
                    _ => !self.state.hidden,
                };
                write_reply(
                    out,
                    &Reply::Bar {
                        visible: !self.state.hidden,
                    },
                );
            }
            Request::Kill => {
                self.stop = true;
                write_reply(out, &Reply::Ok { scope: None });
            }
            Request::Set { id, value } => match self.set(&id, &value) {
                Ok(()) => write_reply(out, &Reply::Ok { scope: None }),
                Err(message) => write_reply(out, &Reply::Error { message: &message }),
            },
        }
    }
}

/// Whether `new` differs from the running `old` in style alone: the theme
/// (`[colors]`), the `[bar]` style keys (`radius`, `popup-radius`,
/// `opacity`, `font`, `fallback-fonts`, `font-size`), the layout's gaps
/// (`padding`, `spacing`, `separator`, the per-module `margins`) and the
/// tooltip delay. Everything else — the bar geometry, the module lists,
/// the outputs policy, the module tables and their bindings — takes the
/// full reload (fresh modules, and surfaces remade where geometry moved).
///
/// The check is fail-closed: every known style field of a scratch copy of
/// `new` is reset to the running value, and the rest must then compare
/// fully equal. A field added to [`Config`](crate::config::Config) or
/// [`Layout`](crate::layout::Layout) later takes the full reload until it
/// is deliberately listed here as style — a new field can never slip
/// through as style-only, silently dropped while the reload answers ok.
fn style_only(old: &Config, new: &Config) -> bool {
    let mut probe = new.clone();
    probe.theme = old.theme;
    probe.font.clone_from(&old.font);
    probe.fallback_fonts.clone_from(&old.fallback_fonts);
    probe.font_size = old.font_size;
    probe.radius = old.radius;
    #[cfg(feature = "popup")]
    {
        probe.popup_radius = old.popup_radius;
        probe.tooltip_delay = old.tooltip_delay;
    }
    probe.opacity = old.opacity;
    // Depth and motion are style too: a shadow, fill or entrance change
    // repaints (and remakes the surface where its room changed, in
    // `restyle`) without restarting any module.
    probe.shadow = old.shadow;
    probe.fill = old.fill;
    probe.motion = old.motion;
    probe.motion_ms = old.motion_ms;
    probe.motion_bounce = old.motion_bounce;
    // The outline and the chrome are style: capsules keep the surface,
    // its margins and its zone, so only the paint and the input region
    // move.
    probe.shape = old.shape;
    probe.chrome = old.chrome;
    probe.layout.padding = old.layout.padding;
    probe.layout.spacing = old.layout.spacing;
    probe.layout.separator = old.layout.separator;
    probe.layout.margins.clone_from(&old.layout.margins);
    probe == *old
}

/// Whether `new` takes the style-only fast path against the running `old`:
/// the differences are style alone ([`style_only`]), and no module was left
/// out when the running bar last started its modules. A module left out as
/// unavailable (no battery, no interface) may have become available since,
/// so that reload takes the full path and retries it; without this an
/// unchanged file would stay style-only and the module would stay absent.
fn takes_fast_path(old: &Config, new: &Config, left_out: bool) -> bool {
    !left_out && style_only(old, new)
}

impl Responder<'_> {
    /// Re-reads the config file and the look layer, and live-applies
    /// them, with the daemon flags overlaid as at start-up. `Err` is the
    /// reply, and the running bar stands exactly as it was: the look
    /// snapshot moves only after the apply succeeds.
    ///
    /// The new colors land at once, and a running look fade stops: the
    /// file holds the colors that apply now.
    fn reload(&mut self) -> Result<(), String> {
        let shown = self.state.content.style.theme;
        let features = crate::look::Features::compiled();
        let state = crate::look::state_dir();
        let pending = crate::look::reload_user(
            self.file.map(PathBuf::as_path),
            self.look,
            &features,
            state.as_deref(),
        )?;
        // The flags over the file, as at start-up: a clash between them
        // (a module the file and a flag place together) refuses the
        // reload with the running bar untouched, like a bad file.
        let mut config = pending.config;
        self.given
            .overlay(&mut config)
            .map_err(|error| error.to_string())?;
        // The gap may have changed since start-up: asked again, keeping
        // the applied one when scoot does not answer.
        crate::follow_gap(&mut config, self.last.followed_gap());
        self.apply(config)?;
        self.state.retheme(shown, None, Instant::now());
        // Committed only once the reload is known good: a refused reload
        // (a flag clash above, a font that vanished in `stage`) leaves
        // the snapshot holding the last applied file.
        *self.look = pending.look;
        for note in pending.notes {
            warn(format_args!("scootbar: note: {note}"));
        }
        Ok(())
    }

    /// Merges the new look layer under the snapshot: the look-scoped
    /// reload. The user file is never re-read, so pending edits wait for
    /// a plain reload. `Err` is the reply, and the running bar stands
    /// exactly as it was: `active` is set only after the apply succeeds.
    ///
    /// With `fade` (the look change's timing, from `scoot look apply`) the
    /// palette cross-fades from what shows to the new look's (see
    /// `fade.rs`); without one it lands at once.
    fn reload_scoped(&mut self, fade: Option<Fade>) -> Result<(), String> {
        let shown = self.state.content.style.theme;
        let features = crate::look::Features::compiled();
        let state = crate::look::state_dir();
        let pending = crate::look::reload_look(
            self.file.map(PathBuf::as_path),
            self.look,
            &features,
            state.as_deref(),
        )?;
        let mut config = pending.config;
        self.given
            .overlay(&mut config)
            .map_err(|error| error.to_string())?;
        crate::follow_gap(&mut config, self.last.followed_gap());
        self.apply(config)?;
        self.state.retheme(shown, fade, Instant::now());
        *self.look = pending.look;
        for note in pending.notes {
            warn(format_args!("scootbar: note: {note}"));
        }
        Ok(())
    }

    // `config` is mutated only to set the module links, which exist only
    // with the `workspaces` or `window-title` feature: a minimal build
    // (`--no-default-features`, CI's scootbar job) would warn on the `mut`.
    #[cfg_attr(
        not(any(feature = "workspaces", feature = "window-title")),
        allow(unused_mut)
    )]
    fn apply(&mut self, mut config: Config) -> Result<(), String> {
        // The workspaces link is plumbing, not configuration: the daemon's
        // Wayland dispatch and the module share this run's one, and the
        // file never sets it (`[workspaces]` is reserved and empty).
        #[cfg(feature = "workspaces")]
        {
            config.modules.workspaces.link = self.state.workspaces.clone();
        }
        #[cfg(feature = "window-title")]
        // The same for the window-title link: the daemon's
        // `wlr-foreign-toplevel-management-v1` dispatch and the module
        // share this run's one.
        {
            config.modules.window_title.link = self.state.title.clone();
        }
        if takes_fast_path(&*self.last, &config, *self.left_out) {
            self.apply_style(&config)?;
        } else {
            self.apply_full(&config)?;
        }
        *self.last = config;
        Ok(())
    }

    /// A style-only reload: the theme, the `[bar]` style keys or the font
    /// moved and nothing else (see [`style_only`]). No module is started,
    /// so every one keeps running with its state — its D-Bus connections,
    /// its child, its shown output — and an open popup or tooltip is
    /// restyled to the new style where it fits its surface, remade where
    /// it does not, and closed where neither is possible
    /// (`State::restyle_popups`), never left showing the old style. Every
    /// output is placed again (new scenes, emptied buffers) and draws once
    /// more at the new style; subscribers hear nothing, since no module's
    /// revision moved. `Err` leaves the running bar exactly as it was:
    /// the font is loaded before anything is touched, as in
    /// [`Self::stage`].
    fn apply_style(&mut self, config: &Config) -> Result<(), String> {
        let placing = config.outputs.to_start(&config.layout);
        let text = if placing.placed().next().is_none() {
            None
        } else {
            let text = font::text(config.font.as_deref(), &config.fallback_fonts)
                .map_err(|error| error.to_string())?;
            Some(text)
        };
        self.state.content.style = config.style();
        self.state.content.text = text;
        #[cfg(feature = "popup")]
        {
            self.state.content.tooltip_delay =
                std::time::Duration::from_millis(config.tooltip_delay.into());
            // A new delay re-arms the hover; an unchanged one leaves it
            // alone, so a shown tooltip is not remade a delay later for
            // a reload that changed nothing about it.
            if self.last.tooltip_delay != config.tooltip_delay {
                self.state
                    .popup
                    .reset_hover(self.state.content.tooltip_delay);
            }
        }
        self.state.restyle(
            Placement {
                bar: config.bar,
                font_size: config.font_size,
                layout: config.layout.clone(),
                policy: config.outputs.clone(),
            },
            self.conn,
            self.qh,
        );
        Ok(())
    }

    fn apply_full(&mut self, config: &Config) -> Result<(), String> {
        // Said only once the reload is known good (see below): a refused
        // reload stays silent.
        let mut notes = Vec::new();
        let content = Self::stage(config, &mut self.state.content.modules, &mut |id, why| {
            notes.push(format!(
                "the {id} module is unavailable, and left out: {why}"
            ));
        })?;
        for note in notes.iter() {
            warn(format_args!("scootbar: note: {note}"));
        }
        // What the next reload retries on: a style-only file still takes
        // the full path while any module is left out.
        *self.left_out = !notes.is_empty();
        // The swap drops what the new bar did not keep: a removed `exec`'s
        // group dies with its module here.
        self.state.content = content;
        // The placement is rebuilt whether or not a module was kept, so
        // subscribers are told every module.
        self.state.events.invalidate();
        // New placement, new style, new font: every output is placed again
        // from scratch (its bar, its modules, its scene and buffers, and
        // whether it has a bar at all; `State::replace_placement`). The
        // scenes are small (one short vector per module) and a reload is
        // rare, so they are rebuilt rather than patched. Fresh scenes start
        // at revision 0, so the old shown record could match the new state
        // and the next turn would draw nothing until the next tick: the
        // canvases are emptied and every output draws once (with no modules
        // placed `stale` is always false, and the removed modules' pixels
        // would stay as ghosts).
        self.state.replace_placement(
            Placement {
                bar: config.bar,
                font_size: config.font_size,
                layout: config.layout.clone(),
                policy: config.outputs.clone(),
            },
            self.conn,
            self.qh,
        );
        // What is placed now decides what the bar holds (`binds`).
        self.state.sync_binds(self.qh);
        Ok(())
    }

    /// What a full reload swaps in. The font comes first: a font that vanished
    /// since validation refuses the reload with the running bar untouched
    /// — nothing is started, nothing is moved out of `old`, nothing is
    /// killed. Only then are the modules started, with `old` handed over
    /// so an unchanged `exec` keeps its child. `Err` leaves `old` exactly
    /// as it was; `Ok` leaves what was not kept in `old` for the caller to
    /// drop (which kills a removed `exec`'s group).
    ///
    /// Whether a font is needed is the layout's answer, not the started
    /// modules': every placed module starts unless the process is out of
    /// file descriptors, and then the bar is past refusing a reload.
    fn stage(
        config: &Config,
        old: &mut Vec<Placed>,
        warn: &mut dyn FnMut(&str, &str),
    ) -> Result<Content, String> {
        let placing = config.outputs.to_start(&config.layout);
        let text = if placing.placed().next().is_none() {
            None
        } else {
            let text = font::text(config.font.as_deref(), &config.fallback_fonts)
                .map_err(|error| error.to_string())?;
            Some(text)
        };
        let modules = modules::start(&placing, &config.modules, old, warn);
        Ok(Content {
            modules,
            text,
            style: config.style(),
            #[cfg(feature = "popup")]
            tooltip_delay: std::time::Duration::from_millis(config.tooltip_delay.into()),
        })
    }

    /// A value for module `id`: an id that is not placed, and any module
    /// that takes no value (every one but `push`), are loud errors, never a
    /// silent ok.
    fn set(&mut self, id: &str, value: &serde_json::Value) -> Result<(), String> {
        let Some(placed) = self.state.content.modules.iter_mut().find(|p| p.id == id) else {
            return Err(agent::not_placed(id, &self.state.content.modules));
        };
        match placed.module.on_set(value) {
            Ok(Update::Changed) => {
                placed.revision = placed.revision.wrapping_add(1);
                Ok(())
            }
            Ok(Update::Unchanged) => Ok(()),
            Err(error) => Err(format!("`{id}`: {error}")),
        }
    }
}

#[cfg(test)]
mod style_tests;
#[cfg(all(test, feature = "exec"))]
mod tests;
