# scoot-dbus: D-Bus

Written from scratch on `std`: Blood ships no D-Bus package. `conn` is bytes in, bytes out, without I/O; `plan` only decides when to call a bus
again; `sys`, `link` and `once` are the sockets. `item`, `menu`, `mpris` and `bluez` read what those programs send, and `a11y*` serves a screen
to a screen reader. `bench/probes/dbus-probe` uses all of it.

- An event's spans point into the connection's buffer and hold until the next read.
- `end` returns false when nothing will be sent: then `refuse` the call, or its caller waits for nothing.
- Strings with a NUL and malformed names are refused when written. Rust sends them, and the bus drops the client.
- The link watches before it calls, and tries a socket that refuses again after 50 ms, then less often.
- Calls that the bus hands over before it grants the name are put off and heard (`later`), or the first notification is lost.
