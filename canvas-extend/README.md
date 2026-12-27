# Canvas Extend (ProCraft plugin)

Grows the canvas outward — like Krita's Image ▸ Increase Canvas Size — with the artwork anchored
where you choose. Six commands in the Layers place of the menu:

- **Extend canvas left / right / top / bottom** — the canvas grows by the amount on the plugin's
  card; the artwork stays put.
- **Extend canvas around** — grows on all four sides; the artwork keeps its centre.
- **Extend canvas to size…** — asks width and height; the artwork sits at the anchor you chose
  (Middle, a corner or an edge).

One command is one undoable step. Only grows: to make the canvas smaller, use the app's own Crop
and Resize. The new area starts as the artwork's background colour (transparency is a goal for a
later version).

## Install

1. In ProCraft: Actions › Plugins, turn **Restricted mode** off.
2. At the foot of **Browse**, **Install from URL**, and type this repository:

       iqbalali/iqbal-procraft-plugins

   (or `https://github.com/iqbalali/iqbal-procraft-plugins`). The app takes the repository's
   newest release — so first publish: make this a public GitHub repository and attach
   `iqbalali.canvas-extend.procraft-plugin` (from `dist/` after packing) to a Release.
3. The import screen says *(not on the plugin list)* — expected and harmless.
4. The plugin installs **off**: flip its switch; the commands are then in the Layers place of the
   menu (and on pen buttons and keys).

## Build

```sh
rustup target add wasm32-unknown-unknown
python ../procraft/tools/pack_plugin_v2.py . --out ../dist
```

## A note on app updates

The plugin drives the app's generated `app.canvas.crop_canvas` method, which may change with the
app. On start it checks `app.api`: if the method has moved, it says so once and does nothing.
Re-test after each app update before publishing a release.
