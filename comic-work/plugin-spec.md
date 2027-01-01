# Guide: the comic-work plugin

Four things: the `white-out` fill (a comic page's balloons cleaned up in one go), `apply-preset`,
the page panel with its thumbnails and size slider, and the pages of a stack numbered — all at
once, or as they are made.

## What it does

A row beside Color Fill in the selection tool's options (both apps, all platforms), styled and
placed like the app's own toolbar buttons, drawn from the plugin's own icon. On its tap:

1. Finds the layer named `balloon-white-out`; none there, it makes one (above the current layer).
2. Selects that layer (an unlocked paint layer, as the old `prepare` checked).
3. Fills the selection white through the app's `fill.selection` — the same fill Color Fill does
   as its tool closes: one undo step, undoing it brings the selection back.

Nothing selected: a notice asks for a selection; the layer is still found or made and selected.

## What it needs from the app

| Need | API | Status |
|---|---|---|
| Find/create layer | `layers.list`, `layers.add { name }` | shipped |
| Select layer | `layers.select { id }` | shipped |
| Fill the selection white | `fill.selection { colour }` | the app's core update (this change) |
| Beside Color Fill | `ui.menu_item { place: "selection", icon }` | the app's core update (this change) |

The old `prepare`/`pick-brush` flow is gone: the fill paints no brush, so no brush is picked, and
the QuickMenu rows for white-out are gone with it (`apply-preset` keeps its QuickMenu row).

## Layout

```
src/lib.rs            // start: white-out fill (beside Color Fill, with its icon), apply-preset,
                      //   the page panel's row; the panel's page answered, the switch followed
                      // white_out: the layer found or made, selected, the selection filled white
                      // apply_preset: as it was
                      // refresh/sync/send_one: the panel's state and its thumbnails
                      // number_pages: the stack shown named 001, 002, ... via gallery.rename
                      // new_page: a page saved for the first time named one past the highest number
src/thumbs.rs         // a page's thumbnail: its package exported, unpacked, its preview PNG read,
                      //   kept by page and revision in the plugin's own folder
src/order.rs          // the gallery's order of every stack's pages, taken whole at every read
src/number.rs         // names as numbers, the next number, a batch's renames (unit-tested)
assets/page-panel.html // the panel's page: stack picker, thumbnail grid, Number pages, slider
```

## The page panel

Shown from the Actions panel's Canvas tab ("Show page panel"), where the app shows its panels, at
the right of the screen: 360 points wide, as tall as it may be, and back again the next time the
plugin starts if it was showing (kept in the plugin's storage, as its thumbnail size and the stack
picked are).

- **Header**: the stack picked (the stacks in the gallery's order) and a refresh button (the
  gallery being opened refreshes the panel too).
- **Main**: the stack's pages as a grid of thumbnails, in the gallery's order. Each thumbnail is
  the picture the app's own gallery shows: the page's package (`document.export`) written into the
  plugin's own folder, unpacked (`files.unzip`), its `QuickLook/Thumbnail.png` read out, and
  everything cleared away. The PNG is kept as `thumb-{id}-{revision}.png`, so a page that changed
  is made again and one that didn't never is. One thumbnail is made every 250 ms, sent to the page
  as base64 in 150 KB pieces.
- **Footer**: **Number pages** (below), and the slider. The slider's least is 48 points, its step
  8; its most is set to the whole width available, read from the page every time it is drawn — at
  its most, one thumbnail fills the width and the rest reflow under it. While it is dragged the
  grid reflows at once (a CSS variable); on letting go the size is kept.

## Numbering

- **Number pages** (the footer's button): the stack shown has its pages named `001`, `002`, ... in
  the gallery's order, through the app's `gallery.rename` — the pages already named what they
  would be are left out (the app's empty-name rule keeps a rename from clobbering a page rightly
  named besides). A page the app can't reach (`not_found`, or `busy`: the page open, being
  written) is answered with a notice, and the rest of the batch still applies.
- **Number new pages** (its card's switch, off at first): the first save of an artwork the gallery
  doesn't have yet, put in a stack whose pages all have numbers, is named one past the highest
  number there through `app.canvas.set_name` while it is still open — one undo-able step, and its
  file follows. A page the person named, and a loose page, keep their names; nothing is ever
  renamed again.

## Tests

- Fill with nothing selected: the layer is still found or made and selected, and a notice asks
  for a selection.
- Fill twice: no second layer; the existing one is selected, wherever it sits in the stack.
- A locked white-out layer (or one that isn't paint): refused with a notice, nothing filled.
- The white-out layer's own pixels hold; what is under and over it doesn't change.
- Undo after a fill: the fill and the selection's end come back together, as Color Fill's do.
