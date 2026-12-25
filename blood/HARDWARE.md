# On a real machine

24 December 2026, an Apple M2 laptop with NixOS (Asahi, kernel 7.1.13, pages of 16 KB), its own
screen of 2560 by 1600 at scale 1.5. Blood is `c1e0c8e89`, built by Nix. The user's session was
locked on another terminal meanwhile and was given the screen back each time.

- `bench/real-screen.sh`: bar, two terminals, launcher, typing, focus; 24 s each. Nine runs of Blood,
  four with `SCOOT_RENDERER=cpu` and five with the GPU: no crash, a clean end.
- Tests: all 1,719 pass there from nothing (`7daf87c49`). At first 5 of 1,589 did not: four named fonts by a path of
  another machine, one ran out of time because of a test's own large buffer.

Text that scrolls as fast as it can, in one of two windows, for 7 s, the programs in turns: three
runs each with the GPU, two with the CPU, which agree within 1 %. Blood is `7daf87c49` (`116f85556` gave the same), Rust is
`eb2856898` built with default features. An update is one read of the client's messages, counted by
`perf stat`; processor time comes in ticks of 10 ms, of which a run has 86 at the least.

| | Blood | Blood before (`c1e0c8e89`) | Rust |
|---|---|---|---|
| GPU drawing: updates a second | 60 | 60 | 47 |
| GPU drawing: processor for each | 2.1 ms | 3.6 ms | 2.8 ms |
| GPU drawing: ioctls for each | 17 | 52 | 41 |
| GPU drawing: memory (PSS) at the end | 83 MB | 99 MB | 117 to 118 MB |
| CPU drawing: updates a second | 60 | 60 | 28 |
| CPU drawing: processor for each | 3.6 ms | 4.3 ms | 16.1 to 16.5 ms |
| CPU drawing: memory (PSS) at the end | 75 MB | 75 MB | 94 to 111 MB |

What made the difference with the GPU: a client's pixels are copied before the first drawing of a
frame, so the driver sends its work once, and the pointer has a plane of its own.

Found by it: a login answer was kept out of dumps only on kernels with 4 KB pages; tests made
dma-bufs of 4 KB; `nix develop` makes socket paths too long for tests.

**Never tried:** a second screen, unplugging, sleep and wake, touchpad and keys by hand, a session
of hours, switching terminals by hand, login and lock with real PAM.
