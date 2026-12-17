# Conformance

PHP is the oracle. The pinned PHP project in `php/` runs every case in `cases/` through
`jaybizzle/crawler-detect` `dev-master` (commit `0a5100bf`) and `jaybizzle/laravel-crawler-detect` v2.1.0 and writes the
results to `fixtures/`. Both the Rust port and the Go port test against these committed fixtures.

```text
conformance/
├── cases/       inputs, one case per call or scenario, each with a stable id
├── php/         the Composer project pinning jaybizzle/crawler-detect dev-master (0a5100bf) and jaybizzle/laravel-crawler-detect v2.1.0
├── fixtures/    PHP's output, generated and committed, with provenance (manifest.json)
└── generate.sh  the regeneration command named in parity.toml
```

Fixture count (`[fixtures] count` in `parity.toml`) is the total number of case entries across all
JSON fixture files listed in `fixtures/manifest.json` (`total_cases`).

Regenerate in the pinned image (`[environment] image` in `parity.toml`), then compare:

```sh
scripts/kit parity regenerate
scripts/kit parity check     # fails if the committed fixtures differ from what PHP generates
```

Never edit a fixture by hand. The `php-parity` skill describes cases, diffs and differences from PHP.
