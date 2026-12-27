# Open source credits

The reference generator scans the actual locked Cargo dependency graph across the six desktop release targets and the production dependencies of `chimera-ui` and its workspace dependencies. It merges these with `components.toml`, deduplicates the license texts, and writes the ignored frontend JSON asset. The About → Open source credits page loads that asset lazily.

Install cargo-about 0.9.2 and the locked pnpm dependencies, then run:

```sh
pnpm generate:credits
pnpm test:credits
```

The release build runs the generator before building the frontend. Development and direct E2E frontend builds without the asset display an explicit missing-credits message. CI tests the generator and the sidecar manifest.

A generated document is a provenance inventory, not a legal clearance or a complete software bill of materials for independently downloaded binaries. Components without verified license metadata are identified explicitly in the manual manifest. The actual binary versions, their transitive dependencies, corresponding-source obligations, and third-party data terms require separate review. Never supply guessed SPDX identifiers or mark an undocumented binary as licensed just to make generation succeed.

## Reviewed npm packages in the pnpm 12.31 graph

The production scan in [#559](https://github.com/MFSGA/Chimera/pull/559) includes optional packages absent from the pnpm 12.9.1 report. A permanent `[[npm-override]]` for every platform would leave stale overrides on other machines. The generator checks the installed metadata only for these exact releases. The shared `accepted` list and stale-override checks remain in force.

- [caniuse-lite 1.0.30001799](https://github.com/browserslist/caniuse-lite/blob/aef76b667ead9acd16d2d9493b890df4473b3dfc/package.json) distributes compact [Can I use](https://caniuse.com/ciu/about) support data. Preserve its own license file and display the source and [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/) attribution. This approval applies only to that version and declaration.
- The [Lix SDK v0.17.0 packaging script](https://github.com/opral/lix/blob/26d4836770366ffb9757896d69cd3b981f1f6006/packages/js-sdk/scripts/prepare-native-package.js) copies the native binary and its repository but omits the license field. The [SDK manifest](https://github.com/opral/lix/blob/26d4836770366ffb9757896d69cd3b981f1f6006/packages/js-sdk/package.json) and Rust workspace declare MIT. The four locked native packages for Darwin arm64, Linux arm64/x64 and Windows x64 use the [original copyright and license](https://github.com/opral/lix/blob/26d4836770366ffb9757896d69cd3b981f1f6006/LICENSE). Their terms still have to pass the MIT policy check.

Review new versions separately. Retire these cases when the reviewed versions leave the production graph or upstream supplies complete metadata and an equivalent attribution. Run `pnpm test:credits` and `pnpm generate:credits --check` on both sides of a package-manager update.
