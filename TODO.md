# TODO

## Web version (hosted on Vercel)

Make the inserts generator available in the browser, hosted on Vercel (`web/`),
alongside the desktop app.

Current status (v0.5.0):

- **UI & core:** The desktop app now uses Dioxus (`desktop/` + `web` feature flag),
  sharing `render.rs`, `pdf.rs`, `sort.rs`, `dex.rs`, and HTML parsers in `scrape.rs`.
- **Scaffolded in `web/`:** `vercel.json`, `api/limitless.js` (SSRF-restricted CORS
  proxy for `limitlesstcg.com` and card scan CDN), and `web/README.md`.

Remaining to go live on Vercel:

- **Browser transport (`scrape.rs`):** Implement async fetching against
  `/api/limitless?url=...` under `#[cfg(all(feature = "web", not(feature = "desktop")))]`.
- **Browser downloads (`platform.rs`):** Trigger Blob downloads for generated PDFs/PNGs.
- **Performance:** Run rendering + `pdf::build` in a Web Worker so ~250 full-art
  inserts with blur keep the page responsive with progress updates.
