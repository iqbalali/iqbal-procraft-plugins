#!/bin/sh
# The folders (sync) tests live behind the app's `sync-tests` feature, so the app's normal
# `cargo test` skips them. Run these here, when sync-files changes.
cd "$(dirname "$0")/../.." || exit 1
exec cargo test -p procraft-core --features sync-tests folders
