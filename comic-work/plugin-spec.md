# Guide: the `white-out` fill in the comic-work plugin

One tap fills what is selected white, on a layer of the white-out's own — a comic page's balloons
cleaned up in one go.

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
src/lib.rs   // start: white-out fill (beside Color Fill, with its icon), apply-preset
             // white_out: the layer found or made, selected, the selection filled white
             // apply_preset: as it was
```

## Tests

- Fill with nothing selected: the layer is still found or made and selected, and a notice asks
  for a selection.
- Fill twice: no second layer; the existing one is selected, wherever it sits in the stack.
- A locked white-out layer (or one that isn't paint): refused with a notice, nothing filled.
- The white-out layer's own pixels hold; what is under and over it doesn't change.
- Undo after a fill: the fill and the selection's end come back together, as Color Fill's do.
