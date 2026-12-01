# Design tokens

What the look of every Nemo program is made of. The values live in `nemo-px` (`shell/px/src/theme.rs`, `gfx.rs`, `font.rs`); this page names
them, says what each is for, and is the place to check before writing a colour or a size into code (a colour written into the code cannot be
changed from the Look editor: `tools/exposure.sh` counts them and may only go down).

## Colour: one accent, every shade derived

A theme is made from a single accent (`Preset { id, name, accent }`); the palette is derived from it for dark and light. The same set goes to
`~/.local/state/nemo/palette.json`, from which `nemo recolor` colours terminals, editors, GTK/Qt and niri's borders.

| Token (`Theme` field) | Role |
|---|---|
| `bg`, `panel`, `surface`, `surface_hi`, `code_bg` | backgrounds from the window down to a raised row; `surface_hi` is hover/raised; `code_bg` is text that is code |
| `border`, `dim`, `shade` | outlines, quiet strokes, the hard pixel shadow under panels and buttons |
| `red`, `blood`, `glow`, `ember` | the accent family: primary, deep (selected), light (emphasis), warm (secondary mark) |
| `selection` | selected text and ranges |
| `text`, `text_dim`, `text_faint`, `text_hi`, `on_accent` | text from normal to faint; `text_hi` is the most contrasting (hover, selected); `on_accent` sits on the accent |
| `ok`, `warn` | state colours: success and warning (errors use `red`) |
| `glass` | how transparent the panels are (0 opaque … 1 glass); blur comes from the compositor |
| `light` | the theme is light |

Presets: `nemo` (violet on graphite, the default), `blood`, `ash`, `sakura`, `amber`, `venom`, `ice`, `dusk`. Text size follows the font scale.

## Type

| Face | Use |
|---|---|
| `PX` (16 px) | all text: Tiny5 (pixel) with the `nemo` look, Noto Sans with `plain`; set per module in settings → look |
| `PX24` (24 px) | large headings and clocks |
| Noto Emoji, Noto Sans Arabic, DotGothic16 | bundled fallbacks (symbols, Arabic, Japanese) so a picture looks the same on every machine |

## Shape

| Token | Value | Note |
|---|---|---|
| Panel box | `BoxStyle { notch: 2, stroke: 1, shadow: 0..6 }` | corners are notched, not rounded: the pixel-art signature; `shadow` is the size of the hard shadow |
| Row height | 22 px (lists), 28 px (buttons), 40 px (toggles with a hint) | the common rhythm of settings pages |
| Icons | drawn from the pixel set (`icons7` 7×7 grid, doubled) and the system theme, nearest-neighbour scaled | the grid is 7×7 so a doubled icon stays crisp |
| Scale | HiDPI draws a physical-pixel buffer and scales the logical canvas by nearest neighbour | `wp_fractional_scale` + viewport |

## Motion and sound

Animations respect "reduce motion" (settings → accessibility) and the lite mode; transitions are short and never carry
information alone. A signature sound set is planned (P9).

## Shared widgets (`nemo-px`)

| Module | What it gives | Used by |
|---|---|---|
| `matchx` | the words of a query, every-word matching, marked ranges, rank | settings search, launcher, clipboard |
| `list` | row geometry, the window following the selection, the selection that belongs to its query, stepping | settings search (the launcher's list moves by its own rules for now) |
| `states` | empty, loading and error states with an icon, a sentence, a hint and an action | settings search, clipboard, the gallery |
| `keyhint` | a key cap and its label, a row of them | the gallery (screens migrate one at a time) |
| `alert` | the five severities with icon, colour, auto-dismiss and the *what / why / fix* template | the gallery; `health` and notifications move to it |

Every pure rule has a unit test in the module. A screen is moved to a shared widget only with an identical golden picture.

## The gallery

`nemo-shell shot gallery` (and `gallery:light`, `gallery:sakura`) draws every component in every state on one sheet with the same code the
shell uses: buttons (plain, primary, danger, ghost; normal, selected, disabled, with an icon), toggles, sliders, fields (empty, filled,
focused, masked), a header, frames, the text roles, the palette swatches, and the shared widgets of `nemo-px`: empty, loading and error states, key hints and the scale of alerts. The three sheets are golden pictures, so restyling a component
changes exactly these pictures. Source: `shell/src/gallery.rs`; add a component there when you add one to `nemo-px`.

What the sheets showed when they were first drawn (findings, to be fixed in P3 with the popups and settings pass):
- the *danger* button and the *selected* button share the same fill, so a selected danger button cannot be told from an unselected one;
- in the light theme the disabled ghost button and the faint text are close to the background;
- a right-to-left sheet and a focus ring on buttons are not drawn yet (the library has no focus ring: keyboard focus is shown by the selected row only).
