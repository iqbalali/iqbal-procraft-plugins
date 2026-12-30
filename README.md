# ProCraft plugins

Source for four ProCraft plugins:

| Plugin | Install from URL (in ProCraft: Actions › Plugins) |
|---|---|
| Page Manager | `https://github.com/iqbalali/procraft-page-manager` |
| Canvas Extend | `https://github.com/iqbalali/procraft-canvas-extend` |
| Sync Files | `https://github.com/iqbalali/procraft-sync-files` |
| Comic Work | `https://github.com/iqbalali/procraft-comic-work` |

## How releases work — what happens on a new update

One command ships an update — bumping, packing, committing, tagging and pushing together:

```sh
tools/release.sh "what changed"                  # every plugin changed since the last tag
tools/release.sh "what changed" page-manager     # just the ones named
```

It bumps the `version` of each plugin named (patch, from its `manifest.json`), packs all four
into `dist/`, commits with the words given, works out the next `v0.1.<n>` tag, and pushes both.
Everything after that is the release workflow's (`.github/workflows/release.yml`), on its own:
   - packs every plugin into `dist/` (it checks out the ProCraft app's repository beside this one
     for the SDK, exactly as a working copy has it);
   - publishes this repository's release (tag, all four plugin files as assets) — this release is
     for reading and direct download only, **not** for installing from: the app takes the *first*
     `.procraft-plugin` asset of a repository's newest release, so a release with several plugins
     in it can't be installed from or updated through;
   - publishes **each plugin to a repository of its own** (`iqbalali/procraft-<name>`): it creates
     the repository if it's missing, seeds its `README.md` (empty repositories have no branch for a
     release to stand on), and makes a release there tagged `v<manifest version>` with that one
     plugin file. That per-plugin repository is what ProCraft installs from and what its Update
     button reads — one repository, one plugin, releases per version.

So after an update: **bump, commit, tag, push — nothing else.** The per-plugin repositories and
their releases follow on their own.

**Publishing an existing tag again** (after adding the token, say): Actions › Release › Run
workflow, giving the tag. A re-run finds each release already there and uploads its files over it,
so a re-run never fails with "a release with the same name exists" and never makes a second
release. A release without a version bump (a tag alone) is safe too: the plugins' own releases
keep their versions, and ProCraft offers no update for what hasn't changed.

## One-time setup (already done once; again only if it lapses)

The per-plugin publishing needs a token, kept as this repository's Actions secret:

1. A classic personal access token with the **repo** scope
   (github.com/settings/tokens → Generate new token (classic)).
2. Added as the secret **`RELEASE_TOKEN`**
   (Settings › Secrets and variables › Actions › New repository secret).

Without it the workflow still publishes this repository's release and logs a warning telling you
to add the token and run again (Actions › Release › Run workflow, giving the tag). With it, a
release whose `v<version>` already exists is uploaded over (`--clobber`), so re-running a tag is
safe.

## The plugins

- **Page Manager** (`page-manager/`) — the pages of a stack numbered as they are made
  (`001`, `002`, …), a full-height side panel showing a stack's thumbnails, move up/down, a `+`
  that makes a new page from a template (Actions › Canvas › *Set page template*), and a
  one-page view. Its order is the plugin's own, kept in its storage; the gallery's order is left
  where it is.
- **Canvas Extend** (`canvas-extend/`) — grows or shrinks the canvas on each side, from a panel of
  arrows.
- **Sync Files** (`sync-files/`) — your artworks and exports kept in a folder you pick, in step
  across your devices (a folder a sync app carries), stacks as folders of their own, and what
  changed there brought into the gallery. Built for ProCraft and ToonCraft from one manifest.
- **Comic Work** (`comic-work/`) — prepares a white-out paint layer and recalls a chosen brush.
  Text presets and full last-used text settings are not implemented yet.
