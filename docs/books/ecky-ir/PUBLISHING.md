# Book Sources, Build Pipeline, and Publishing

## Source ownership

- **Book (*Parametric Craft*):** `introduction.md` plus ordered chapters `chapters/01-first-part.md` through `chapters/08-verification-and-production.md`. Reading order is defined in `BOOK_CHAPTER_FILES` inside `scripts/ecky_ir_content.ts`. Each chapter embeds its complete source via `<!-- example: ../examples/craft/<name>.ecky -->`; edit the `.ecky` file once rather than duplicating code blocks.
- **Canonical models & assets:**
  - `examples/craft/*.ecky` holds the ten chapter and calibration-coupon models.
  - `assets/craft/*.png` holds deterministic Z-up studio renders produced directly from native Direct OCCT STLs (`scripts/render_book_assets.mjs`), each bound to its source SHA-256 by a `.manifest.json` sidecar.
  - `assets/diagrams/*.svg` holds vector technical diagrams for axes, clearances, ports, threads, and captive joints.
  - Web and in-app builds hash every `.ecky`, `.png`, and `.svg` filename by its content SHA-256 prefix for immutable browser caching, and prune stale hashed outputs automatically.
- **Language Reference & Agent Reference:** `ecky-ir-corpus.md` is the single canonical source for the organized Language Reference (`public/docs/ecky-ir.md`) and bounded Agent Reference (`public/docs/ecky-agent-reference.md`). `export_agent_prompt` refreshes the generated Operation Index and Compiler Surface safety-net table from Rust's `ecky_language_surface` registry.
- **In-app guided workshop:** `missions/manifest.edn` and `missions/level-01..06.md` remain the interactive workbench challenge progression and are independent of the book reader.

## Build graph

1. `npm run sync:book-source` projects `public/docs/ecky-ir.md`, `public/docs/ecky-agent-reference.md`, and `public/tutorials/ecky-book.md`. `npm run check:book-source` fails on drift.
2. `npm run build:book` runs synchronization, builds the standalone print HTML and multi-file EPUB 3 under `target/book/dist/books/`, and publishes fresh artifacts into `public/docs/` (pruning stale hashes).
3. `npm run build:docs-site` builds the unified Tactical Midnight web edition (Book + Language Reference + `docs.js` + `search-index.json` + content-hashed assets/examples) under `target/book/dist/docs-site/`.
4. `npm run build` runs `prebuild` (`build:book`) before bundling the desktop application.
5. `npm run generate:docs` runs `sync:book-source`, `generate:prompt`, `build:book`, `build:docs-site`, and `generate:skill`.

To refresh studio renders after editing a chapter `.ecky` model:

```sh
cargo build --manifest-path src-tauri/Cargo.toml --features cli --bin ecky
npm run build:book-assets
npm run generate:docs
npm run check:book-source
npm run test:unit
npm run typecheck
```

Isolated docs browser verification:

```sh
DOCS_E2E_PORT=43459 npx playwright test --config=sites/docs/playwright.config.ts
```

## Deployment

The repository `Dockerfile` builds `sites/landing` plus `build:book` and `build:docs-site`, then serves `/`, `/docs/`, `/docs/chapters/`, `/docs/search-index.json`, `/docs/ecky-ir.md`, and `/docs/ecky-ir-field-guide.epub` through `nginx.conf` via Kamal (`../hetzner_playground/bin/kamal ecky deploy`). Pushing this repository runs CI only; deploy production only when explicitly requested.
