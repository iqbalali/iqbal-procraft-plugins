# Save Folder (ProCraft plugin)

Keeps a copy of every artwork in a folder you pick, on your machine, where sync apps
(Syncthing, Dropbox, …) can reach it. The app's own store stays where it is — this is a
mirror, not a relocation.

- **Save artworks to the folder** — after each save settles, the artwork is written there as one
  file (the same file Share makes), named after it, and renamed with it. A file there the app
  didn't write is never overwritten.
- **Copy exports there** — time-lapses and other exports land in the folder too.
- **Bring in changes from the folder** (off as installed — careful: newer files in the folder
  replace the ones in your gallery; changed on both sides, both are kept as copies).

Nothing in the folder is ever deleted.

## Install

1. In ProCraft: Actions › Plugins, turn **Restricted mode** off.
2. At the foot of **Browse**, **Install from URL**, and type this repository:

       iqbalali/iqbal-procraft-plugins

   (or `https://github.com/iqbalali/iqbal-procraft-plugins`). The app takes the repository's newest
   release — so first publish: make this a public GitHub repository and attach
   `iqbalali.save-folder.procraft-plugin` (from `dist/` after packing) to a Release.
3. The import screen says *(not on the plugin list)* — expected and harmless.
4. The plugin installs **off**: flip its switch, then pick the folder on its card.

Updates come from the same repository: push a new version, cut a new Release with the new packed
file, and the Plugins page offers it when you check.

## Build

```sh
rustup target add wasm32-unknown-unknown
python ../procraft/tools/pack_plugin_v2.py . --out ../dist
```
