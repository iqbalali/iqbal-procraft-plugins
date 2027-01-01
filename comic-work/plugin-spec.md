# Guide: the comic-work plugin

Three things: the `white-out` fill (a comic page's balloons cleaned up in one go), `apply-preset`,
and the pages of a stack numbered — all at once, or as they are made.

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
| Fill the selection white | `fill.selection { colour }` | shipped |
| Beside Color Fill | `ui.menu_item { place: "selection", icon }` | shipped |
| In the gallery's overflow | `ui.menu_item { place: "gallery" }` | shipped |

The old `prepare`/`pick-brush` flow is gone: the fill paints no brush, so no brush is picked, and
the QuickMenu rows for white-out are gone with it (`apply-preset` keeps its QuickMenu row).

## Layout

```
src/lib.rs            // start: white-out fill (beside Color Fill, with its icon), apply-preset,
                      //   Renumber pages in the gallery, the switch on the card
                      // white_out: the layer found or made, selected, the selection filled white
                      // apply_preset: as it was
                      // number_pages: a stack's pages named 001, 002, ... via gallery.rename
                      // new_page: a page saved for the first time named one past the highest number
src/order.rs          // the gallery's order of every stack's pages, taken whole at every read
src/number.rs         // names as numbers, the next number, a batch's renames (unit-tested)
```

## Numbering

- **Renumber pages** (in the gallery's overflow, on a stack): the stack has its pages named `001`,
  `002`, ... in the gallery's order, through the app's `gallery.rename` — the pages already named
  what they would be are left out (the app's empty-name rule keeps a rename from clobbering a page
  rightly named besides). A page the app can't reach (`not_found`, or `busy`: the page open, being
  written) is answered with a notice, and the rest of the batch still applies.
- **Number new pages**: the first save of an artwork the gallery
  doesn't have yet, put in a stack that has numbered pages among it, is named one past the highest
  number there through `app.canvas.set_name` while it is still open — one undo-able step, and its
  file follows — and is moved to its numerical place, just after the page numbered one less,
  through `gallery.move` (the app's own drag's move; the gallery puts a new artwork first,
  newest first, so without this it sits above `001`). A page the person named, and a loose page,
  keep their names; nothing is ever renamed again. Always on: no setting.

## Tests

- Fill with nothing selected: the layer is still found or made and selected, and a notice asks
  for a selection.
- Fill twice: no second layer; the existing one is selected, wherever it sits in the stack.
- A locked white-out layer (or one that isn't paint): refused with a notice, nothing filled.
- The white-out layer's own pixels hold; what is under and over it doesn't change.
- Undo after a fill: the fill and the selection's end come back together, as Color Fill's do.
