# TODO

## Web version (hosted on my personal website)

Make the inserts generator available in the browser, hosted on my personal site,
alongside the desktop app.

Things to work out:

- **Approach.** Either compile the existing Rust app to WebAssembly (eframe/egui
  runs on the web, and `render.rs`, `pdf.rs`, `sort.rs` and `dex.rs` are already
  pure Rust), or build a separate web UI that calls the same core compiled to WASM.
- **Fetching from Limitless TCG.** Browsers block cross-origin requests to
  limitlesstcg.com (CORS), so the web version needs a small proxy (e.g. a
  serverless function on the same host) for the set list, card lists and images.
  Cache responses, keep traffic polite, and check Limitless's terms.
- **Native-only bits to replace:** the folder picker (`rfd`), writing files to disk
  and "Show in Finder". On the web the PDF is a browser download instead.
- **Performance.** Rendering ~250 full-art inserts with blur in WASM; use a Web
  Worker so the page stays responsive, and show progress.
- **Hosting.** Static files plus the proxy on the personal site, with a link from
  the GitHub Pages download page.

## UI polish

- Give the desktop app a visual design pass (consider the tasteskill Claude skill).
