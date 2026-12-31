# Sync Files (ProCraft & ToonCraft plugin)

Keeps your files in a folder you pick — on your machine, where sync apps (Syncthing, Dropbox,
iCloud, …) can reach them — as well as in the app, and brings in what changed there. The app's own
store stays where it is: this is a mirror, not a relocation. One plugin file for every app its
manifest names (ProCraft and ToonCraft).

- **Keep artworks in a folder** — after each save settles, the artwork is written there as one file
  (the same file Share makes), named after it and renamed with it. A file there the app didn't
  write is never overwritten: unchanged here, the artwork waits for the folder's copy to come in;
  changed on both sides, the folder's copy comes in beside it as a new artwork.
- **Copy exports there** — a time-lapse you export lands in the folder too, named after its artwork
  with `time-lapse` after it; any other video as the app named it.
- **Bring in changes from the folder** (told as the gallery opens, off as installed — careful: a
  newer file in the folder replaces the one in your gallery; changed on both sides, both are kept)
  and **Pull** (on its card and in the gallery) — the same, asked for. A pull that would write over
  an artwork the gallery has holds back and says of it; asked again, it goes ahead.
- **Push** (on its card and in the gallery) — what was waiting for its saves to settle is written
  now, and every artwork of the gallery's is looked at: only what changed is written.
- **Delete artwork copies from folder** (off as installed) — deleting an artwork takes its recorded
  file with it when the folder's file is unchanged; a changed or unrecognised one is kept. What
  deletion was missed is retried at the next Push. With it off, the files and their record stay for
  a later Push.

## Stacks as folders

A artwork in a stack is kept in a folder of the folder's own, named after the stack (made when the
first artwork of it is kept there, renamed with the stack), so the folder holds the gallery's
stacks as they are. The stacks' order and the gallery's own order are noted with the folder (in
`ProCraft.json`, what the devices share) and kept again as the gallery opens — the gallery's order
kept as far as the app's way in reaches: within the stacks. A file brought in that no artwork has
yet goes into the stack its folder tells, or stays loose.

## Notes on the folder

What it wrote and read is noted with the folder (`files.note`), read leniently and written whole;
the notes go when another folder is chosen. A folder that can't be reached is told of once, until
it can be again.

## Install

1. In ProCraft (or ToonCraft): Actions › Plugins, turn **Restricted mode** off.
2. At the foot of **Browse**, **Install from URL**, and give this repository:

       https://github.com/iqbalali/procraft-sync-files

3. The plugin installs **off**: flip its switch, then pick the folder on its card.

## Build

```sh
rustup target add wasm32-unknown-unknown
python ../../procraft/tools/pack_plugin_v2.py . --out ../dist
```
