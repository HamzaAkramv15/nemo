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

## Where this goes next

Phase P1 plans a component gallery (`nemo open gallery`) that renders every component in every state, in both themes, right-to-left and three
accents, as one golden picture, so a visual change anywhere changes one picture. Until it exists, `tools/golden.txt` covers the surfaces.
