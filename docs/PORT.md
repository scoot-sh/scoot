# What "done" means here

The goal (user, 2026-12-23): all of scoot and its apps in Blood, fast, each proven to work. It is reached: the Rust programs are
gone from `main` and lie at the tag `rust-final`. The rule still holds for what comes, with that tag as the other side.

A part is done when it

1. does what the Rust one does, side by side: same input, same pixels, same replies, same requests to other programs
   (`PARITY.md` has what is otherwise on purpose);
2. beats Rust on build and test time, processor time, memory and size (`SPEED.md`);
3. has its rules in a core without I/O, so that a model walks every order of a small world, or random ones of a large;
4. has tests that fail when the code is broken: planted bugs show it (`bench/plants`, `TESTS.md`);
5. ends every loop and bounds every size that foreign bytes can set: files, fonts, clients, the bus.

How code is designed: "Rules of the design" in `ARCHITECTURE.md`. It is no transliteration: what can be seen from outside stays
the same, and inside nothing is kept because Rust had it.

Blood's own packages are used where they do. scootbg reads its pictures itself (`scootbg/rows/`, `scootbg/webp/`), for Blood's `image`
makes none of more than 64 million pixels, where Rust's scootbg shows 268 million, and only whole ones: a gigabyte for the largest, and
for every other one more memory and time than Rust. What those readers follow of others' code is named in `../NOTICE`.
