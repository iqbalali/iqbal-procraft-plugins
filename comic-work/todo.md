# TODO

## WHITE OUT PLUGIN

Update to comic-work plugin

### Step 1: Remove current white-out behaviour
Quick menu is no longer required.

### Step 2: Add alternative white-out behaviour
Current: On the freehand select tool, tool options appear at bottom with Add, Remove, Invert, Copy & Paste, etc.

New: A new item in the tool options next to Color fill, that behaves like color fill, except it should:

1. check if layer exists called balloon-white-out, if not, create it.
2. Select the balloon-white-out layer
3. Fill the selection with white (it should mimic existing color fill except it should select white color and it should apply to the same white-out-layer)

## IMPLEMENTATION STATE (done in code; to ship)

Done:

- **App core (procraft repo):** `PluginPlace::SelectionTool` (place `"selection"`); `ui.menu_item`
  takes an optional `icon` (path data on the 24-unit grid, kept through restarts); new plugin
  method `fill.selection { colour }` (mimics Color Fill: fills the selection on the current layer,
  one undo step, the selection ended); iOS/desktop/Android selection toolbars render the plugins'
  rows after Color Fill (dynamic button count, popovers follow); docs updated (`docs/plugins/v2.md`).
- **Plugin (comic-work):** old `prepare`/`pick-brush` removed; new `white-out` command registers
  beside Color Fill with its own icon and fills the selection white on `balloon-white-out`;
  `apply-preset` as it was. Plugin builds (`cargo build --release`).

### After the procraft API updates: push and build for all platforms
1. Push the procraft repo (the API core updates), then build for all platforms: iOS (ProCraft and
   Pocket), desktop, and Android (ProCraft and ToonCraft) — the new bindings and place reach each
   build only once its platform is built against the pushed core.
2. Only then release the comic-work plugin (`tools/release.sh`): it requires the app that ships
   `place: "selection"` and `fill.selection` — bump its `minAppVersion` to that app version first.

