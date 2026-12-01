# Pokémon Inserts (Web / Vercel scaffold)

This directory scaffolds deploying the Dioxus Rust application to Vercel as a WebAssembly SPA paired with a serverless CORS proxy for Limitless TCG.

## Structure

- `vercel.json` — Vercel build & SPA rewrite configuration.
- `api/limitless.js` — SSRF-restricted proxy for `limitlesstcg.com` HTML pages and card scan images, with edge caching.

## Remaining steps to activate the web build

1. Install the Dioxus CLI and WASM target:
   ```bash
   rustup target add wasm32-unknown-unknown
   cargo install dioxus-cli
   ```
2. Implement the browser transport & download adapter under `#[cfg(all(feature = "web", not(feature = "desktop")))]` in `desktop/src/`:
   - `scrape.rs`: async fetch via `/api/limitless?url=...` (using `gloo-net` or `reqwest` WASM).
   - `pipeline.rs`: run insert rendering & `pdf::build` in a Web Worker (or chunked async task) so the UI stays responsive.
   - `platform.rs`: trigger a browser Blob download for generated PDFs/PNGs instead of `rfd` / `open`.
3. Preview locally or deploy `web/` on Vercel:
   ```bash
   cd desktop
   dx serve --no-default-features --features web
   ```
