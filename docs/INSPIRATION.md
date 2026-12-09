# Where some ideas came from

Neri's bar shapes and its dynamic notch were designed after looking at three projects. Nothing was copied: the code, the shapes and the pixels are Neri's own.

| Project | Licence | What Neri took from it (the idea only) |
|---|---|---|
| [crest](https://github.com/andrealo20/crest) by andrealo20 | GPL-3.0 | a notch that is one row of live information when closed (song, timer, hardware, clock) and opens on hover or click into tools |
| [latto](https://github.com/Fadilix/latto) by Fadilix | none stated | an island that shows the clock at rest, what plays, and alerts (volume, brightness, notifications), and expands into tabs on hover |
| [Ripple](https://github.com/theoneand33/Ripple) by theoneand33 | MIT | a rich set of tabs (overview, media, calendar, system, notifications, timers) and click-through outside the island |

Neri's own implementations live in `shell/src/bar.rs` (the shapes, the notch and its card) and `shell/src/barlib.rs` (bar designs).
