# scootlock: the lock

How a lock begins and ends: `../../docs/ARCHITECTURE.md`. `core` is the rules without I/O: what may be typed, asked, shown, and when it opens.
`checker` is this side of the talk with `scootlock-check`, which must lie beside `scootlock`: it asks PAM (`../scootpam`) and runs in a process
of its own, so that a PAM module that crashes costs one try and not the locker.

- The password's memory is kept out of core dumps and forked children, and wiped when sent, cut or forgotten; so are the key
  events it came from. Two copies are out of reach: the kernel's while a packet is on its way, and the one PAM frees itself.
- `scootpam/converse.c` is one line of C: Blood refuses every way found to take the address of a function that C calls.
- Only the two small bands that change are kept in memory; the ground is drawn once and given away.
