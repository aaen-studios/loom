# store

The iPhone app's page on the App Store, in English, one file each. `calx scripts/appstore.calx submit` puts them on the version it sends to App Review ([RELEASING.md](../RELEASING.md)), with What's New from the release's notes ([release-notes/](../../release-notes/README.md)), so a change here goes out with the next release. A file that's missing or empty is left as App Store Connect has it.

| File | Field | Limit |
|---|---|---|
| [`description.txt`](description.txt) | Description | 4000 characters |
| [`keywords.txt`](keywords.txt) | Keywords, separated by commas | 100 characters |
| `promotional.txt` | Promotional Text, which can change without a review | 170 characters |
| [`beta-description.txt`](beta-description.txt) | TestFlight's Beta App Description, for outside testers (`appstore.calx beta`) | 4000 characters |
| [`what-to-test.txt`](what-to-test.txt) | What to Test on each build outside testers get, with the commit after it | 4000 characters |
| [`support-url.txt`](support-url.txt) | Support URL | |
| [`marketing-url.txt`](marketing-url.txt) | Marketing URL | |

The name, the subtitle, the privacy policy's address, the category and the screenshots are set once on App Store Connect (RELEASING.md, "Before the first review"). Keywords don't name other companies' apps or trademarks, which App Review refuses.
