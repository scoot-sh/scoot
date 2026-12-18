//! The screen a password is typed into: what scootlock and scootgreet
//! share, so the lock screen and the login screen are one design. The
//! places everything goes ([`layout`]), the backdrop baked once per output
//! ([`bake`], [`picture`]), the two regions that change ([`band`],
//! [`view`]), the clock's text ([`clock`]), the look ([`look`]), the keys
//! ([`input`]), the loop's timers ([`timer`], [`drive`]) and one output's
//! surface with its buffers ([`surface`]), and which output gets the card
//! ([`placement`]).
//!
//! The user's AccountsService picture is read here too
//! ([`account_picture`]).
//!
//! What a screen says and does (when to check a password, what a failure
//! reads) is its app's.

pub mod account_picture;
pub mod bake;
pub mod band;
pub mod clock;
pub mod drive;
pub mod image;
pub mod input;
pub mod layout;
pub mod look;
pub mod picture;
pub mod placement;
pub mod surface;
pub mod timer;
pub mod view;
