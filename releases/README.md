# The list of versions

`stable.json` and `preview.json` are what every copy of the app reads to know whether there is a new version. They are signed, and made by [`tools/release-list.mjs`](../tools/release-list.mjs): a change by hand is
refused by the app. `notes.json` is what the next one says. See [how a version is published](../docs/releasing.md).
