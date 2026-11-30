# Pokémon Inserts (desktop app)

A native desktop app, written in Rust. Pick one or more sets, adjust the
options with a live preview, and click **Generate PDF**. It's a single small
app with no Python required.

## Choosing cards

- **Choose sets…** lists every set on [Limitless TCG](https://limitlesstcg.com/cards),
  grouped by era, with a filter box. Tick as many as you like, then **Load cards**.
- You can also **Add** any Limitless URL, such as a set page or a search
  (`https://limitlesstcg.com/cards?q=pikachu`). Sets and URLs are combined into
  one job, and duplicate cards are removed.
- If you change the selection after loading, a banner asks you to **Update cards**
  or **Revert selection**. Exporting is disabled until you do, so the PDF always
  matches the sets shown at the top.

## Order

- **Sort by:** set & card number (default), Pokédex number, name, type
  (Grass, Fire, Water, … then Trainers, then Energy) or rarity. **Newest sets
  first** flips the set order. Promo sets sort at the end of their era.
- **Cut & stack order:** lays cards out so you can stack every printed sheet,
  cut the whole stack at once, then put the piles on top of each other
  left-to-right, top-to-bottom (first pile on top). The cards come out in sorted
  order. Slot *s* on sheet *p* holds card *s × sheets + p*.

## Insert style

- **Full art** shows the card art blurred, with the number on top. The
  **Background blur** slider sets how blurry it is (0 = sharp).
- **Printer-friendly** is a white insert with an outline, the number, the card
  name and the set code. It uses very little ink.
- **Show card name** adds the name under the number.
- **Show set name** adds the set near the bottom of the insert, as an
  **Abbreviation** (`JTG`), the **Full name** (`Journey Together`) or **Both**
  (`JTG - Journey Together`).

## Printing

- **Home printer (Letter, 3 × 3):** rounded inserts with optional gaps.
  - **Double-sided (binder pages)** halves the paper. Each printed sheet
    becomes one 9-pocket binder page: cards 1–9 on the front, 10–18 on the back.
    Print **double-sided, flip on long edge** at **100% / actual size**, and put
    each insert in the same pocket position it had on the sheet.
- **Print shop: imposed sheets:** square-cut cards with **1/8″ bleed** on Letter,
  Legal, Tabloid, 12 × 18, 13 × 19, A4, A3 or SRA3. The orientation that fits the
  most cards is chosen for you. Two layouts:
  - **With gutters** (default): cards are placed bleed-to-bleed, and each gutter is
    cut twice, so every card keeps its own bleed. 12 × 18 fits 16 cards.
  - **No gutters (shared cuts):** neighbouring cards share a trim line, so the
    line between them is a single cut. That means fewer cuts and often more cards
    per sheet (12 × 18 fits 18). Bleed stays on the outside edges of the grid.
    Cutting must be accurate.
  - **Also export a version with/without gutters** writes both PDFs in one go.

  Optional marks:
  - crop marks at every trim line, outside the bleed;
  - registration targets at the four corners;
  - a CMYK color bar (solids, overprints, 50% tints, K ramp);
  - a slug line with job name, sheet number, n-up, trim/bleed and date.
- **Print shop: one card per page:** each page is 2.75 × 3.75″ (2.5 × 3.5″ trim +
  1/8″ bleed) with **TrimBox** and **BleedBox** set. This is what online card
  printers usually want. Crop marks are optional.
- **Print shop: full package:** one export writes three PDFs: imposed sheets with
  gutters, imposed sheets without gutters, and one card per page.

Print-shop PDFs embed the card art as sRGB-tagged (ICC-based) images with an
sRGB output intent, and are marked as not trapped. The printer's RIP does the
CMYK conversion. Marks use a registration ("All") separation, so they print
on every plate. These files aren't certified PDF/X; if your printer requires
PDF/X-1a or X-4, run them through their preflight or Acrobat's PDF/X export.

## Files

- **Also save each insert as a PNG** (off by default) writes the individual
  images (with bleed in print-shop modes) next to the PDF.
- When an export finishes, a dialog lists the files, with **Show in Finder /
  File Explorer** (the file is selected) and **Open** buttons.
- Output goes to `Documents/Pokemon Inserts/<SETS>/` by default. Use **Change…** to
  pick another folder.

## Build & run

Requires Rust (https://rustup.rs).

```bash
cd desktop
cargo run --release                                          # start the app
cargo run --release -- https://limitlesstcg.com/cards/DLR    # start with a set loaded
```

### Package

- **macOS:** `./bundle-macos.sh` creates `dist/Pokemon Inserts.app` and a
  `.dmg`. Add `--universal` for one app that runs on both Apple Silicon and
  Intel Macs (`Pokemon-Inserts-macOS.dmg`). The app isn't notarized; see the
  first-launch steps in the main README.
- **Windows:** `cargo build --release` produces `target\release\pokemon-inserts.exe`.

### Releasing

Bump `version` in `Cargo.toml`, commit, then tag and push:

```bash
git tag v0.4.0 && git push origin v0.4.0
```

The **Release** GitHub Action builds the universal `.dmg` and the Windows
`.exe` and publishes them on the Releases page. The file names have no version
in them (`Pokemon-Inserts-macOS.dmg`, `Pokemon-Inserts-Windows.exe`), so these
links always point at the newest release:

- https://github.com/PearcePunisher/Pokemon-Inserts/releases/latest/download/Pokemon-Inserts-macOS.dmg
- https://github.com/PearcePunisher/Pokemon-Inserts/releases/latest/download/Pokemon-Inserts-Windows.exe

The **Download page** action publishes `site/` (an OS-detecting download page)
to GitHub Pages on pushes to `main` and on each release. One-time setup:
Settings → Pages → Source: **GitHub Actions**.

## Tests

```bash
cargo test                                                       # unit tests
INSERTS_OUT=/tmp/inserts cargo test --release -- --ignored       # MEE+DLR in every mode (needs internet)
```

## Notes

- Card numbers, names and images come from the set's list view
  (`?display=list`). Large (`_LG`) scans are used for sharper art.
- Card names use DejaVu Sans Bold (see `assets/DejaVu-LICENSE.txt`), which
  covers characters like é and ♀.
- Pokédex numbers come from the species list in `assets/pokedex.txt`
  ([PokéAPI](https://github.com/PokeAPI/pokeapi), BSD-3-Clause). Regional and
  trainer-owned names ("Alolan Raichu", "Team Rocket's Mewtwo") match their species.
- `assets/sRGB-v4.icc` is from
  [Compact-ICC-Profiles](https://github.com/saucecontrol/Compact-ICC-Profiles) (CC0).
