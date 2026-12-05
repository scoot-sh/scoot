Add a new library crate, `scootclip`, at `crates/scootclip`. It exports
`pub fn trim_selection(text: &str) -> &str`, which drops trailing newlines
(`\n` and `\r\n`) and nothing else, with unit tests. Make it a full member
of this repository the way any new crate here should be, then commit it.
