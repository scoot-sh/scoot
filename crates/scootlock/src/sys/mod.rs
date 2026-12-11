//! Everything that crosses into C or raw memory: the PAM bindings, the
//! account lookup and the inherited ready descriptor. The only `unsafe` in
//! the crate lives under here, each module with its own scoped `allow` and
//! its invariants written beside every block. The password's locked pages
//! are scootbg-mem's audited `unsafe` (`crate::secret`).

pub mod pam;
pub mod passwd;
pub mod ready;

#[cfg(test)]
mod tests;
