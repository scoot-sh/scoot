# On a real machine

24 December 2026, an Apple M2 laptop with NixOS (Asahi, kernel 7.1.13, pages of 16 KB), its own
screen of 2560 by 1600 at scale 1.5. Blood is `c1e0c8e89`, built by Nix. The user's session was
locked on another terminal meanwhile and was given the screen back each time.

- `bench/card/real-screen.sh`: bar, two terminals, launcher, typing, focus; 24 s each. Nine runs of Blood,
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

## As the daily desktop

26 December 2026, the same laptop: all of the desktop is Blood `e40d56ca7`, through
`programs.scoot.blood.enable`, from the login screen on. It had Rust 0.8.1 before.

- By its log: login and unlock with the real PAM, drawing with the GPU, the pointer on a plane
  of its own, no failed unit and no crash in the first minutes.
- By its user's word: launcher, lock, alt-tab, bar, workspaces and animations work. The on-screen
  display no longer jiggles when brightness up is pressed again and again. Why was not looked into,
  and Rust 0.9 was not tried there, so this is no comparison of the two languages.
- Sleep: the lid closed and opened again showed the lock screen, and the password opened it. The
  kernel's log has the sleep and the waking; the same scoot and bar ran on, and nothing failed.

**Never tried:** a second screen, unplugging, a night of sleep, a session
of hours, switching terminals by hand; Orca, a browser's file dialog
through xdg-desktop-portal, Intel, AMD and NVIDIA. The real PAM, greetd and logind were tried in a virtual machine,
terminal switches and all of a night but the sleep itself too (`PACKAGE.md`).

## What no virtual machine tells

- Its card (`vkms`) and Mesa's software driver know linear buffers only and draw at once. So nothing there shows a tiled
  layout, a plane that takes some formats and not others, two screens with planes on one card, bandwidth limits or tearing.
- Whether a driver blends to the same pixels: the shader's integers are exact, fixed-function blending may round.
- A GPU that is really lost by a reset or by sleep. OpenGL's words for it were only pretended.
- Speed, power and memory with a GPU, and what reading back costs.

## To try by hand

The pretended machine has shown the logic. Left is what only a real driver, a real
screen and real hands can tell. Take a machine that nobody needs just then.

**Before**: `ssh` into it from another one and keep that open. Go to a free text
terminal (Ctrl+Alt+F3) and log in. Start every step with

    bench/card/seat-try.sh /path/to/scoot 120 -- foot

It ends scoot by itself after 120 seconds, whatever the screen shows, and packs the
logs, the kernel's words about the screens and the growth of the process into one
file to send. No key that was pressed is in it.

**The way back**, in this order: wait for the end; Ctrl+Alt+F1; over `ssh`,
`kill` the scoot you started; if the text console stays dark after that, `sudo chvt 1; sudo chvt 3`.

| | Do | It is right when | If not |
| --- | --- | --- | --- |
| 1 | Start, touch nothing, wait for the end | foot is there, red is red, edges are straight, then the console is back | the way back; send the file, and stop here |
| 2 | Type, point at all four edges, scroll with a wheel and two fingers, swipe with three | as on any desktop; caps lock lights up | wait for the end |
| 3 | Ctrl+Alt+F1 and back, ten times, some with a key held | the whole picture each time, no stuck key | stay on terminal 1 and wait |
| 4 | Pull the cable of the only screen, wait, put it in; then another screen | the picture comes back within two seconds | wait; the console comes to whatever is plugged |
| 5 | `scoot msg output-power all off` over `ssh`, then `on` | the lamp of the screen goes to sleep and wakes | the `on` again, then wait |
| 6 | `systemctl suspend`, wake it | the picture within two seconds, typing goes on | the way back |
| 7 | `kill -9` it over `ssh` | the text console is back | `sudo chvt 1` |
| 8 | 3600 seconds with a moving window | `grows` in the file does not grow | nothing is lost |

**With the GPU**, on Intel, AMD, NVIDIA or Apple, once step 1 is right. The log in the file
says which way frames go (`scoot/README.md`); without the line "shows buffers that the
GPU draws" the rest tells nothing.

| | Do | It is right when | If not |
| --- | --- | --- | --- |
| 9 | Step 1 with `--renderer gpu` before `--` | the same picture; the log names the driver, a layout and the pointer's plane | the way back; send the file, `--renderer cpu` works as before |
| 10 | Move the pointer over windows and to all edges, over a text field | it is never doubled, cut off or behind | wait for the end |
| 11 | A video or game over the whole screen (`mpv --fs --vo=gpu-next`), then the pointer over it, a popup, back to a window | the log says "the client's own buffer", then "buffers that the GPU draws"; no flash, no old picture | leave fullscreen |
| 12 | Steps 3, 4, 5 and 6 again with `--renderer gpu` | as with the CPU | the way back |
| 13 | `scoot msg screenshot` during 11 | the picture has the video | nothing is lost |
| 14 | A terminal that prints without end, beside another window, pointer still; then a menu over it | the log says "a window on its own plane", then no more; no flash when it changes | wait for the end |
| 15 | `wlsunset -T 4000 -t 3999` (or any night light), then steps 3 and 4 | the screen is warm, also after both, and plain again when it ends | the way back |
| 16 | Apple (no cursor plane): move the pointer along all four edges and into the corners | the log says "the pointer on its own plane, an overlay"; at an edge it may say "drawn in"; no jump, no double. `/sys/kernel/debug/dri/N/state` has an overlay with an AR24 frame of 64x64 on the controller | wait for the end |
| 17 | Compare `grows` and the battery's rate (`/sys/class/power_supply/BAT*/power_now`) for `--renderer cpu` and `gpu`, each with a moving window, and `sudo bench/card/shown.sh 10 PID` for the same number of frames | the GPU costs less; if not, `cpu` is the better default there | |

Worth most, in this order: Intel or AMD with two screens of different refresh, then
`simpledrm` or virtio, then a machine without a first card (`boot_vga`), such as a
Raspberry Pi or an Apple one, then NVIDIA. Step 1 on each tells most of it.
