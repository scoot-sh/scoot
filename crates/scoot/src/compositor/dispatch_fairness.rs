//! Keeping one client from holding the compositor: a client that writes
//! requests without pause must not stop scoot from serving every other
//! client, its input and its timers.

#[cfg(test)]
mod tests;
