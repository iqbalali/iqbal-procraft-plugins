# TODO

- [x] File removed from the folder is no longer rewritten on its own (as `Filename 2.procraft`,
  `Filename 3.procraft`, …): it is noted as taken away and only an explicit Push puts a file back,
  under the name it had. Its name is free again while it is gone, so no numbered copies.
- [x] Fewer false "(from folder)" copies: a document saved again as the folder's file holds (same
  content, newer save) comes in over the gallery's copy, not beside it as a copy; notes from
  before content was noted have it noted at a look (a few at a time).
- [x] The Push notification dot shows with keeping off (manual mode): it stands for unpushed
  changes whenever a folder is picked, and Push works without keeping on.
- [x] Automatic writing is slower: a document waits a minute after its last save (was ~20s), and
  still writes ~5s after it is left.

Remaining:

- Copies that already exist (`Filename 2.procraft`, `… from folder.procraft`) aren't merged or
  cleaned up — only their creation is stopped. A one-time merge with a notice could do it.
- Old behaviour worth keeping an eye on: the dot's logic and manual-mode Push are new.
