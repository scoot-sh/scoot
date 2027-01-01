---
title: IPC troubleshooting
description: "What the socket refuses, the resource bounds behind it, and the symptom for each."
url: /msg/troubleshooting/
sidebar_label: "Troubleshooting"
order: 6
---

The socket says no in known ways: the ten bounds an agent can hit and
what to do about each.

## What the socket refuses

The first eight are refusals with a reason, an ordinary `error` reply.
The last two cannot be: one drops a peer that is not reading, and the
other shortens a wait.

- **One request line may be at most 1 MiB.** Past that the connection
  is told so and closed.
- **`type` text is limited to 16,384 characters per request.** Split
  longer text across several `type` requests. Text that holds a modifier
  for nearly every character (all capitals) can be refused from about
  6,000 characters on, with nothing typed, as the program would be told
  more than it can take at once.
- **One screenshot per connection per 16 ms frame.** A second one inside
  the same frame is refused, not queued; retry after a frame. The
  refusal arrives *before* the reply to the capture it follows, so a
  client pipelining screenshots matches replies by content, not by
  position.
- **The `--tty` GPU scanout tier can refuse a capture with a retry**
  (`--renderer gpu` in a `gpu-scanout` build only): as `nothing has been
  scanned out yet` before the first frame, and as `the current frame is
  held for direct scanout; retry once a composite frame lands` when a
  fullscreen window's buffer is on screen directly and the capture could
  not force a composited frame (for example while VT-switched away; see
  [backends](../scoot/backends.md)). Treat both as retryable.
- **One capture in flight per connection.** Any other request arriving
  on that connection meanwhile is refused with a retry. `scoot msg`
  sends one request per connection and never meets this, and a capture
  does not refuse a request on *another* connection.
- **Four captures in flight at once, across every client.** Past four,
  the next capture is refused with a retry.
- **At most 64 connections at once**, across every client. A 65th is
  refused with a message naming the limit and closed.
- **A new connection under file-descriptor pressure is refused.** With
  fewer than 16 fds free process-wide, a new IPC connection is refused
  with `refused: scoot is under file-descriptor pressure` and closed,
  leaving existing connections alone; retry in a moment. (New Wayland
  clients are cut off earlier, below 128 free.) Ordinary use never comes
  near either line.
- **A connection whose peer stops reading is dropped**, ten to twenty
  seconds after the last byte it took, with nothing sent. Reading
  *slowly* is fine: draining a multi-megabyte screenshot over a minute
  costs nothing. A client that sends a request, shuts down its write
  side and never reads the answer is treated as gone.
- **`wait-idle` waits at most 60 seconds**, whatever `--timeout-ms`
  asks for: the answer comes back at the minute mark at the latest. A
  waiting `wait-idle` holds its connection (one of the 64) and cannot
  notice its client dying until it answers.

## Resource bounds

Sizes a Wayland client or a config supplies are bounded too. Ordinary
use sits far below all of these.

| Bound | Value | What happens past it |
| --- | --- | --- |
| `wl_shm` pool size | 512 MiB each | Protocol error on `create_pool`. |
| Live `wl_shm` pools per client | 128 | Protocol error on the excess `create_pool`. |
| Live `wl_buffer`s per client | 512 | Protocol error on the creating object, whatever created it (pool, dmabuf, single-pixel). |
| Process-wide free fds | 128 for Wayland, 16 for IPC | Below 128 free, a new Wayland connection gets an immediate EOF, and a client already holding past 128 live buffers or 64 live pools is refused its next one; below 16 free, a new IPC connection is refused with a message. |
| Manager/list binds per client | 8 | Window-list and display-management globals combined. The ninth bind is closed with `finished` and announces nothing. |
| Unredeemed activation tokens | 64 | Across all clients, expired ones swept first. A spawn past a full table gets no token. |
| Live capture frame objects per client | 16 | The protocol's own `duplicate_frame` error, which disconnects the client. |

A client's declared minimum window size cannot exceed the largest
output's usable area, and `gap` and `cursor_size` have upper bounds as
well as lower ones (see [configuration](../scoot/configure.md)).
