# Open source credits

The reference generator scans the actual locked Cargo dependency graph across the six desktop release targets and the production dependencies of `chimera-ui` and its workspace dependencies. It merges these with `components.toml`, deduplicates the license texts, and writes the ignored frontend JSON asset. The About → Open source credits page loads that asset lazily.

Install cargo-about 0.9.2 and the locked pnpm dependencies, then run:

```sh
pnpm generate:credits
pnpm test:credits
```

The release build runs the generator before building the frontend. Development and direct E2E frontend builds without the asset display an explicit missing-credits message. CI tests the generator and the sidecar manifest.

A generated document is a provenance inventory, not a legal clearance or a complete software bill of materials for independently downloaded binaries. Components without verified license metadata are identified explicitly in the manual manifest. The actual binary versions, their transitive dependencies, corresponding-source obligations, and third-party data terms require separate review. Never supply guessed SPDX identifiers or mark an undocumented binary as licensed just to make generation succeed.
