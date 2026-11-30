---
title: "A client the backend disconnects keeps its socket until another client's request"
status: "open"
area: "core"
priority: "low"
blocked: null
---

# A client the backend disconnects keeps its socket until another client's request

Filed 2026-11-29 from the scootbar tooltip flake investigation (#1011).
Serves **daily-drive**: a client cut off should learn it at once, not sit
deaf.

## The gap

wayland-backend's `Client::kill` only marks a client killed
(`server_impl/client.rs`, fork rev `70f81e00`); its socket is closed in
`cleanup`, which runs only inside `dispatch_client` and
`dispatch_all_clients`. scoot dispatches clients when the display's epoll
fd is readable, so a client killed during `flush_clients` (its outgoing
buffer full) while no client sends anything keeps an open socket: it sees
no hang-up, stays in `poll`, and receives nothing. Observed with scootbar,
the session's only client, during the tooltip test's injected pointer
flood: alive, in `do_sys_poll` with no timeout (gdb, `/proc/PID/wchan`),
deaf for 8 s, while scoot had logged `wayland client disconnected`.

#1011 removes the trigger seen there: scoot now lets a lagging client's
outgoing buffer grow to 1 MiB (`compositor/client_buffer.rs`) instead of
disconnecting it at 4 KiB. A kill now needs a client that has stopped
reading for megabytes of events, which gains nothing from learning it
sooner; this entry is the remaining gap, not a reachable harm today.

## What to do

After any flush that may have killed a client, run the backend's cleanup
(a zero-timeout `dispatch_clients` from an idle or ping source), so the
socket closes and the client sees the hang-up. Pin it with a raw client
that stops reading until killed and must then read EOF without any other
client sending.

## Not in this ticket

The kill policy itself (the 1 MiB cap).
