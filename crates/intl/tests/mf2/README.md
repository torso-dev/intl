# Unicode MessageFormat 2 test suite (vendored)

These files are the conformance tests from
[unicode-org/message-format-wg](https://github.com/unicode-org/message-format-wg/tree/main/test/tests),
at commit `16372a6a02f41728be472a5921ba7c91774edeac` (2026-10-19), unmodified. They are under the
Unicode License v3 (`LICENSE`).

`../conformance.rs` runs every test against `torso-intl`. Tests that need the suite's own test
functions (`:test:function`, `:test:select`, `:test:format`) are skipped, as are those tagged
for optional features Torso Intl doesn't implement (listed in `SKIPPED` there, with reasons).
To update: copy `test/tests/` from a newer commit, update the commit above, and rerun.
