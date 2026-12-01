//! Tests for the window switcher: the focus history and the cycle as pure
//! state, the key table, `[switcher]`, and the whole thing on a live
//! headless `State` (binds, keys, IPC, events, timers, every cancel path).

mod cycle;
mod keys;
mod live;
mod mru;
mod settings;
