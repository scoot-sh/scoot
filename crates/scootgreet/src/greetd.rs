//! The greetd client: the frame codec, the answer frame that carries a
//! secret, the pure conversation with its cancel discipline, and the socket:
//! blocking for the headless `scootgreet login`, never blocking for the login
//! screen. Nothing here draws or reads a keyboard.
//! The design is `https://linear.app/yackey-labs/document/scootgreet-design-def78e92022a`, "The greetd client".

pub mod answer_buf;
pub mod client;
pub mod conversation;
pub mod frame;
pub mod link;
pub mod lockout;
pub mod secret;
