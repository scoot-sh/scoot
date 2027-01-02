# How it is built

The programs of scoot, each a package here, on a few shared ones. What each file does is said in its first lines;
this page is what no single file can say. `README.md` has how to build and test.

## The packages

An arrow is "is built on". There is no circle, and an edit reaches only what stands above it.

    programs   scoot      -> scootctl, scoot-core, scoot-xwm, scoot-gl, scoot-cursor, scoot-dbus, scoot-look, scootkit
               scootbar   -> scoot-zone, scootui (fonts only), scoot-look, scoot-dbus, scootkit
               scootlaunch -> scootui, scoot-dbus, scoot-secret, scootkit
               scootnotify, scoot-greet, scootlock
                          -> the same, scoot-zone
               scootbg    -> scoot-zone, scootkit
               scootctl   -> scoot-ipc, scoot-look, scootkit
               scoot-portal -> scoot-dbus, scootkit
               scootlock-check -> scootpam -> scoot-secret, scootkit      (sees the password, so: no fonts, no pictures)
    shared     scootui    -> scoot-svg, scoot-look, scoot-secret, scootkit    surfaces, keyboard, drawing with fonts
               scoot-secret -> scootkit                                   what stands beside a password
               scootkit   -> scoot-common, scoot-system                   Wayland's client side, the loop, processes, shapes
               scoot-zone -> scootkit                                     the time zone, read by a process of its own
               scoot-ipc, scoot-look -> scoot-common, scoot-system
               scoot-core, scoot-cursor -> scoot-common
    alone      scoot-common, scoot-system, scoot-dbus, scoot-xwm, scoot-gl, scoot-svg
    tools      scoot-protocols (writes scoot/protocol from XML), scoot-prove (for tests)

- **`scoot-common` is pure functions**, so whoever uses it grants no C calls. What two packages need goes there, or
  into `scootkit` if it touches the machine. Two copies have drifted apart before: the lock once printed a character
  that turns text around, which `scootkit` spelled out.
- **What differs from one system to the next is asked of `scoot-system`**: sockets by name, locks, folder lists, links,
  mapped files, the command line, and how a program starts itself again. Its functions have the names of Blood's std. To
  bring a program to another system, change them there, and not in those who call; `scripts/check-repo-rules` refuses the
  std's own elsewhere. What is the same everywhere (`open`, `read`, `poll`, `env`) stays with the std. C functions of our own
  stand behind a service (`scootkit.sys.Sys`, `scoot.sys.Sys`, `dbus.sys.Sys`), for which a `main` can provide another.
- **A package lists the C functions it declares itself**, and no others; those of what it is built on come with
  `allow_ffi: true`. One that declares none but hands out `Libc` says `ffi: Ffi {}`. `blood check` lets a missing
  name pass; a release build refuses it.
- **A package that others take from is no program**: Blood gives the machine to a `main` only where no package has it in
  its `deps`, and the probes in `bench/` take from the programs. So `scootlock-main`, `scootnotify-main`, `scootbg-main`,
  `scoot-greet-main`, `scoot-look-main` and `scootctl-main` only grant what the program needs and call its `start`.
- **`scoot` is one package on purpose.** With the wire and the protocols apart, `blood check` after an edit took 27 s
  of processor time, not 3, and the tests no less (f2a481eed). What an edit waits for is the tests that run each time.

## Rules of the design

What can be seen from outside is Rust's. Inside, nothing is kept because Rust had it.

1. **Rules are cores without I/O**: events in, decisions out, time as a number. So a test plays every order of a small
   world, without a screen, socket or clock. A thin rim does what they decide.
2. **What must not be cannot be written**: an enum with its data, not flags side by side. A `match` has no `_` where a
   new case must be thought of, so the compiler lists the places.
3. **`needs` stays narrow.** It says in the type what a function can touch; only `main` and what hands out layers
   takes `Host`.
4. **Warm paths take no memory**, held by `@budget(max_heap_allocs: 0)` in a test.
5. **One of each**: one loop (`scootkit.turn`: every source and alarm is a named variant), one way to draw, one reader of
   looks (`scoot-look`), one description of a setting, a flag, a message.
6. **Drawing is on the CPU**; the GPU gives the same pixels or it is not used.
7. A client, a file, an icon, a font, a look and an X server are foreign: every one has limits, and past them that one
   is refused, never the session.

Kept in mind: all of the compositor is one process, and a trap ends the session. A model check needs a limit of states,
and a hostile test one of memory (`ulimit -v`): both have used up a machine.

## The compositor

`scoot.world` (`state.blood` and the files with `fn World.`) is all it knows, and touches nothing. `scoot.server`
(`server.blood` and the files with `fn Server.`) is the sockets, clock and devices around it. `Server.turn` is the loop: tell
what is owed, sleep until a `Source` wakes it, hear, answer callers, draw if a frame is due.

### The life of a frame

1. A client's bytes come in (`Server.hear`); `protocol/`, which is generated, checks them and makes a typed request.
   `request.act` hands it to the function of its protocol, such as `World.surface_request`.
2. `commit` puts the changes in place (`surface`) and notes the damage. If the client's GPU still draws, the commit waits
   in line (`sync`) and everybody else goes on.
3. `World.settle` lets `scoot-core` lay out the windows if one came, went or changed, and tells each its size.
4. When `pace` says that a screen's turn has come, `motion` moves what slides, `scene` makes the list of pieces in
   that output's pixels, and `plan` says where it differs from the last frame. A frame that shows nothing new does not
   start the wait for the next, up to a few between two beats (`Pace.blank`): a new panel asks for its size with an empty
   commit, and its picture comes a moment later.
5. `paint` (CPU) or `glass` (GPU) draws only that. Both work from the same plan.
6. Where it goes: nowhere (headless), into the host's buffers (`nested`), or to a screen. There `feed` and `route` choose
   between a client's own buffer, one that the GPU drew, and memory; a refusal takes the next way, and `monitor` keeps
   what is on its way to the glass.
7. Clients hear that they were seen (`World.presented`), buffers are given back, and nothing runs until the next news.

### The life of a key

1. libinput, the host, `scoot msg key` or a remote device all come to `Server.strike` with who they are
   (`grip.Source`). `grip` knows who holds what; a key held twice is told once.
2. A terminal switch goes first. Then xkbcommon takes the key (`keys`), and says the modifiers and what it gives alone.
3. `Server.grabbed` asks, in this order: the question before quitting (`question`), the open switcher, the key bindings
   (`bind`), the shortcuts that programs registered. Behind a lock only bindings that say so are run. While a locker
   starts, keys go to nobody, so that a password typed too soon is seen by no one.
4. What nobody took goes to the client with the keyboard, or first to an input method (`ime`).
5. Going up, it is forgotten by whoever took it down. A device that vanishes lets go of all it held.

### The life of a lock

1. A key, idleness, `scoot msg lock` or logind's "going to sleep" start the locker (`locker`). Before sleep scoot
   holds logind back until nothing of the session is to be seen (`sleep`).
2. `scootlock` first starts its checker, `scootlock-check`, a process of its own that asks PAM, and waits until it says
   that it is ready. No checker, no lock: a session that nothing can open is worse than an open one.
3. It asks for the lock. From then on nothing but its surfaces is drawn or gets input (`guard`: `Closing`). It hears
   `locked` when it has drawn and every screen shows it, or a screen has said nothing for a second (`Closed`).
4. The password is typed into locked memory (`scoot-secret/line`), goes to the checker, and is wiped. Only the checker's one
   packet `Y` makes a `Yes`, and only a `Yes` opens (`Do.Open`): opening without one does not compile.
5. If the checker dies, the next Enter starts another. If the locker dies, the session stays shut, the screen says so and how
   to get out (`plight`), and lockers are started, with growing waits, until one works (`relock`).

The login screen is the same card with greetd in the checker's place (`scoot-greet/flow`).

### What others cannot take from the lock

Whoever holds the rest, the locker that scoot started gets in: 4 places, 64 pools and 16 descriptors are kept for that process
and what it starts (`berth`). It is known by its pid, so one that detaches from scoot before it connects is a client like
others. 8 more descriptors are for callers of the control socket, one of whom may ask for the lock. They are held open and let
go of for the one call that needs them. `WAYLAND_SOCKET` is not used: the first program of a lock script would use it up.

Linux counts descriptors on their way by user, against the soft limit of whoever sends the next one, so any program can keep
all others from sending. Such a refusal is no closed connection (`scootkit/post`): that one call is made again under the hard
limit, and nothing we start ever sees that one. If it is still refused, an app waits up to 5 s; scoot tries that client again
after 20 ms and serves the others.

`bench/lock/lock-in.py` has 64 processes take it all, and then locks. `bench/compositor/sleep-full.py` lets the machine fall asleep instead,
with a pretended logind: the session is locked before the delay is let go of, also when the locker never says a word. They and `bench/in-flight.py` run only through
`bench/as-other.sh`, as a user that nobody is: as yours they would keep your own programs from sending.

### Turns on the control socket

`scoot/desk.blood` serves callers in rounds of 8 ms, and each caller for 2 ms of one, always one request at least. The next
round begins with whoever is to come, after windows had their turn. Nothing is read from a caller while a line of his is
still to be served, or while he waits for an answer (`wait_idle`, a change of look, a reload with its wallpaper): what he sends
stays in his socket, and he can send no more once that is full. Rust closes the connection after such a wait; here it
goes on. One who hangs up while he waits is let go at once.

### Who is heard

All clients' sockets are behind one epoll descriptor (`crowd`), so a turn costs the same beside 5 and 1000 connections. What
else is waited for is kept in it too (`Server.keep`): the server names it all in every turn, in the same order, and the system
is only asked when a name, descriptor or `stamp` is another. An answer then takes three calls: wait, read, write. **Who opens
something anew under the same name changes its `stamp`:** a bus or a card may go and come back within a turn, with the same
number. What is there for a moment, such as a fence, goes to `turn` and makes that one a `poll`, and so is all that is kept
while more than 256 clients are ready, so that a key does not wait for them. A connection goes by its place. What was ready may be cut off in the same turn and its place
taken: then the new one is read once for nothing. A socket that the kernel will not add (it has a limit by user) is polled by
itself. `bench/speed/crowd-cost.py` measures it.

### Who has the pointer

`World.settle` finds what is under the pointer once a round, and only when the shape of what is there changed (`World.moved`):
not for a picture that is only another, nor for an input region that says the same again. So nothing can go round and round,
and nobody's idle time ends. What comes to a resting pointer is told `enter` alone; a hand that moves onto it is `enter` and
`motion`, since programs take a motion for the user's. When a surface moves under a pointer that rests, its client hears of it
at once if a hand was on it (`Seat.hovers`), else before the next button, turn of the wheel or gesture (`Seat.behind`,
`catch_up_pointer`). A button that is down, or on its way down, keeps the pointer where it is, also over nothing; a window that
confines it keeps it under a panel or menu until a hand moves. `bench/compositor/rest-cost.py` measures it.

### Numbers from clients

**Every signed whole number of a Wayland request is brought within 2^28 of 0 where it is read** (`wire.FAR`), by the code that
`scoot-protocols` makes, so no handler can forget it. Two of those multiplied, times any scale, fit in 64 bits, and a few added
fit in 32; a test works out the largest of each. All others come as they were sent, any 32 bits: unsigned ones (keys, serials,
layer and buffer sizes, axes), fixed-point ones and sizes of shared memory. Make those 64 bits wide before you add or multiply. The control socket's places and sizes have the same bound, and X size hints X's own.

**What a commit brings is judged together**, before any of it counts: a source that is not in the buffer refuses the whole
commit. If its viewport is gone there is nobody to blame, and the surface is not drawn.

**A trap ends the session.** Bounds and arithmetic are checked, so a mistake traps, and Blood 0.0.23 cannot hold a trap to one
client: even a function that C calls ends the process. So a trap must not be reached. `model_tests` has clients that mostly
send the largest numbers there are; `bench/compositor/number-storm.py` does it over real sockets at every scale, on the CPU or the GPU, and
prints a seed; `bench/plants hostile` plants the bugs.

`bench/compositor/request-storm.py` is the other half: every request of every protocol, the one tried least first, also on what events
bring. It says at its end which it never got taken: chance aside, what a tablet's own objects are asked (a seat without hardware has
no tablet, and none of ours ever has a pad, as in Rust; `tablet_tests` sends all 13), touch, which we refuse, and the timelines of a
GPU (`bench/card/vkms-hostile.py`). What only the X server may ask, it asks in `number-storm.py --x`.

**`bench/outside-numbers.py` reads the sources for what could trap**, in CI and before each push: sums in 32 bits or fewer, one
unsigned number less another where bytes from outside are read, shifts and divisions by a name, a place or an allocation by a
number that nothing compared, and rows of a part that may be empty. What holds all the same says so in a mark, `// Bounded: why`,
on its line or above its function; a mark that is for nothing is refused too.

**Where that check ends.** It is no proof. Of the 84 functions in which the compiler (`blood build --emit ir`, then `clang -O3`)
keeps a check of narrow sums, shifts or divisions it finds 79. The other five were read, and who changes them reads them again:
`Crowd.forget` (crowd.blood) and `Head.pave` (lane.blood) add to small counts, `Card.pair` (drm_planes.blood) and `bit`
(scoot-xwm/facts.blood) shift by a place in a short list, and `label` (toast.blood) divides by a maximum that `Settings.compose`
has found to be above 0. It never asks about signed sums in 64 bits, and about unsigned ones only where bytes from outside are read:
with 2^28 as the largest factor they have room, and they were read one by one. Nothing notices a new one that has not.

## Adding something

The first two lists were followed with a made-up app and protocol at f918661c2; the others are read from the code.

**An app or package**

1. A folder with `package.blood` (copy `scoot-portal`'s, its empty `ffi` too, under a name no other package has) and
   `main.blood`: `pub fn main() -> u8 needs { std.sys.Host, std.os.Libc }`, and `scootkit.base.keep_std()` first.
2. Its folder in `workspace.blood`. Only a new package from outside needs `blood pkg lock`.
3. Tests in `*_tests.blood`. `scripts/blood-test` and CI find them by themselves.
4. To ship it: a row in `programs` of `nix/blood-apps.nix`, and one in `nix/blood-distro.nix`, whose build says which
   libraries the row forgot. Package names, flake outputs and the switch follow from them.

**A Wayland protocol in the compositor**

1. Its XML into `scoot-protocols/xml/`, then `scoot-protocols/make.sh`. That writes `scoot/protocol/`, the kinds of
   object, and the client's side for tests.
2. `blood check` names the `match` in `scoot/request.blood`: a row for each interface.
3. A file for what it does, with `fn World.NAME_request`; `scoot/flat.blood` is the shortest.
4. A row in `global` of `scoot/globals.blood`, and `GLOBALS` one higher: `globals_tests` fails until then.
5. If an object keeps a place in the world: a row in `scoot/fault_tests.blood`, which looks through everything after each
   step of the random parties.

**A setting of the compositor**: a word in `Key`, a row in `settings_table`, and the arm in `Options.put` that the compiler asks
for. File, limits, notes, reload, help and default config come from the row.

**A flag or setting of the bar**: a row in `scootbar/flags.blood`.

**A module of the bar**: a variant in `scootbar/module.blood` and its place in `LISTED`; the compiler names the rest.

**A request or action of `scoot msg`**: a variant in `scoot-ipc/request.blood` or `action.blood`, with its words and help. JSON,
command line and refusals are derived; the compiler asks for the arm in `scoot/obey.blood` or `scoot/translate.blood`.

**A look's setting**: a line in `scoot-look/apps.blood`, and an arm in the app. **Nothing reminds you of the arm**: apps match
settings by name, with an arm for the rest.
