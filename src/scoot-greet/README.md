# scootgreet: the login screen

`flow` is the talk with greetd as a core without I/O, with the answer in locked memory: typed, framed and sent in one place. `controls`, `corner` and
`people_row` say what has the keyboard, what is open and where things are; `powers` is suspend, restart and shut down through logind;
`greeter` is the loop. `supervise`, `vigil` and `journal` are `scootgreet session`: cage, signs of life, the way back to a text login, the log.
`hears` and `reader` are for a screen reader.

Otherwise than Rust, on purpose: the list of people and the session button stay on low outputs; a late Enter after a question timed
out does nothing; avatars are read when first in sight; two seats that save at once do not undo each other. A look's `display-font` is
not used. The same in both: a long button name leaves the window on outputs lower than it.
