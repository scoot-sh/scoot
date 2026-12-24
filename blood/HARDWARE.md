# On a real machine

24 December 2026, an Apple M2 laptop with NixOS (Asahi, kernel 7.1.13, pages of 16 KB), its own
screen of 2560 by 1600 at scale 1.5. Blood is `c1e0c8e89`, built by Nix. The user's session was
locked on another terminal meanwhile and was given the screen back each time.

- `bench/real-screen.sh`: bar, two terminals, launcher, typing, focus; 24 s each. Nine runs of Blood,
  four with `SCOOT_RENDERER=cpu` and five with the GPU: no crash, a clean end.
- Tests: 1,584 of 1,589 with 16 KB pages. Four of the rest named fonts by a path of another
  machine, one ran out of time because of a test's own large buffer. Both are mended since.

Text that scrolls as fast as it can, in one of two windows, for 7 s. Two runs or more each, which
agree within 3 ticks of 100 a second:

| | Blood | Rust 0.8.1, as installed |
|---|---|---|
| CPU drawing: processor, of one core | 25 % | 44 % |
| CPU drawing: memory (PSS) at the end | 75 MB | 93 MB |
| GPU drawing: processor, of one core | 20 % | 13 % |
| GPU drawing: memory (PSS) at the end | 104 MB | 121 MB |

**Not known:** how many frames each showed, so the first row may compare different work. Rust has the
pointer on a plane of its own; Blood drew it into each frame.

Found by it: a login answer was kept out of dumps only on kernels with 4 KB pages; tests made
dma-bufs of 4 KB; `nix develop` makes socket paths too long for tests.

**Never tried:** a second screen, unplugging, sleep and wake, touchpad and keys by hand, a session
of hours, switching terminals by hand, login and lock with real PAM.
