# scoot-look: looks

Reads, checks and renders looks: one file of tokens that colors and shapes the whole desktop. `apps.blood` lists what a look may set
in each app; the look's checker and all apps read that one list. Also here: the catalog, base16 import, a look from a picture,
sunrise, fades between colors (`shift`) and the state folder with its record and link.

## How an app follows a look

`scoot look apply` renders the look into a folder, points the link `look` in the state folder at it, and asks the compositor, each bar
and the notifications to read it again. The launcher, the lock and the login screen read it when they start; the login
screen's state folder is `/etc/scoot`.

| App | Request on its own socket | Answer |
|---|---|---|
| bar | `{"easing":"ease-out","fade-ms":300,"protocol":1,"type":"reload-look"}`; without the first two it changes at once | `{"type":"ok","scope":"look"}` or `{"type":"error","message":...}` |
| notifications | `{"protocol":3,"type":"reload","scope":"look"}` | the same |

`scoot_look.Reader.Notifications.follow(state)`, or `.Bar`, `.Launcher`, `.Login` (the lock's too), gives the settings and notes, and each
setting is one arm of a match in the app. The user's own keys win. The bar takes a file whole or not at all, the others leave out
what is wrong; a missing or broken look changes nothing in a running app. Text never fades through its ground's color.

Messages and the names of rendered folders are Rust's, so that both programs can share a cache.
