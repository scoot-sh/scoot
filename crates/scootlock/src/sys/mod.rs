//! Everything that crosses into C: the PAM bindings and the account
//! lookup. The only `unsafe` in the crate lives under here, each module
//! with its own scoped `allow` and its invariants written beside every
//! block. The password's locked pages are scootbg-mem's audited `unsafe`
//! (`crate::secret`).

pub mod pam;
pub mod passwd;

#[cfg(test)]
mod tests;
