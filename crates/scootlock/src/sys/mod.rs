//! Everything that crosses into C or raw memory: the PAM bindings, the
//! account lookup and the locked secret pages. The only `unsafe` in the
//! crate lives under here, each module with its own scoped `allow` and
//! its invariants written beside every block.

pub mod mem;
pub mod pam;
pub mod passwd;

#[cfg(test)]
mod tests;
