# On a real machine

24 December 2026, an Apple M2 laptop with NixOS (Asahi, kernel 7.1.13, pages of 16 KB), its own
screen of 2560 by 1600 at scale 1.5. Blood is `c1e0c8e89`, built by Nix. The user's session was
locked on another terminal meanwhile and was given the screen back each time.

- `bench/real-screen.sh`: bar, two terminals, launcher, typing, focus; 24 s each. Nine runs of Blood,
  four with `SCOOT_RENDERER=cpu` and five with the GPU: no crash, a clean end.
- Tests: 1,584 of 1,589 with 16 KB pages. Four of the rest named fonts by a path of another
  machine, one ran out of time because of a test's own large buffer. Both are mended since.

Text that scrolls as fast as it can, in one of two windows, for 7 s; two runs each, which agree
within 3 %. An update is one read of the client's messages, counted by `perf stat` (a page flip
for each in Blood's CPU mode, where nothing else asks the kernel for anything).

| | Blood | Rust 0.8.1, as installed |
|---|---|---|
| CPU drawing: updates a second | 60 | 28 |
| CPU drawing: processor for each | 4.3 ms | 16.4 ms |
| CPU drawing: memory (PSS) at the end | 75 MB | 93 MB |
| GPU drawing: updates a second | 60 | 46 |
| GPU drawing: processor for each | 3.6 ms | 2.8 ms |
| GPU drawing: ioctls for each | 52 | 41 |
| GPU drawing: memory (PSS) at the end | 104 MB | 121 MB |

With the GPU, 57 % of Blood's time is glTexSubImage2D copying the terminal's pixels, which lie in
shared memory; Rust copies them too. Rust has the pointer on a plane of its own; Blood drew it
into each frame.

Found by it: a login answer was kept out of dumps only on kernels with 4 KB pages; tests made
dma-bufs of 4 KB; `nix develop` makes socket paths too long for tests.

**Never tried:** a second screen, unplugging, sleep and wake, touchpad and keys by hand, a session
of hours, switching terminals by hand, login and lock with real PAM.
