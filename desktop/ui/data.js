// Pokemon Inserts: sample data for the interface prototype.
// Every figure the screen shows is computed from these rows. Values marked SAMPLE must be replaced by the
// real Limitless TCG set list (desktop/src/scrape.rs) before publishing.
(() => {
  // SAMPLE: the set list the picker shows. Codes, names, release dates and main-set card counts.
  const SETS = [
    { code: 'PRE', name: 'Prismatic Evolutions', series: 'Scarlet & Violet', date: '2025-01-17', cards: 131 },
    { code: 'SSP', name: 'Surging Sparks', series: 'Scarlet & Violet', date: '2024-11-08', cards: 191 },
    { code: 'SCR', name: 'Stellar Crown', series: 'Scarlet & Violet', date: '2024-09-13', cards: 142 },
    { code: 'SFA', name: 'Shrouded Fable', series: 'Scarlet & Violet', date: '2024-08-02', cards: 64 },
    { code: 'TWM', name: 'Twilight Masquerade', series: 'Scarlet & Violet', date: '2024-05-24', cards: 167 },
    { code: 'TEF', name: 'Temporal Forces', series: 'Scarlet & Violet', date: '2024-03-22', cards: 162 },
    { code: 'PAF', name: 'Paldean Fates', series: 'Scarlet & Violet', date: '2024-01-26', cards: 91 },
    { code: 'PAR', name: 'Paradox Rift', series: 'Scarlet & Violet', date: '2023-11-03', cards: 182 },
    { code: 'CRZ', name: 'Crown Zenith', series: 'Sword & Shield', date: '2023-01-20', cards: 159 },
    { code: 'SIT', name: 'Silver Tempest', series: 'Sword & Shield', date: '2022-11-11', cards: 195 },
    { code: 'LOR', name: 'Lost Origin', series: 'Sword & Shield', date: '2022-09-09', cards: 196 },
    { code: 'ASR', name: 'Astral Radiance', series: 'Sword & Shield', date: '2022-05-27', cards: 189 },
  ];
  const SERIES = ['Scarlet & Violet', 'Sword & Shield'];

  // SAMPLE: the job as it stands. The selection, and the selection used for the last export.
  const SELECTED = ['SSP', 'PRE'];
  // SAMPLE: card names known to the prototype. Every other name comes from Limitless TCG at runtime and shows as a dash.
  const NAMES = { 'SSP-1': 'Exeggcute' };

  // SAMPLE: sheet sizes in inches (desktop/src/pdf.rs Geometry is the source of truth)
  const SHEETS = [
    { id: 'letter', name: 'Letter', w: 8.5, h: 11 },
    { id: 'tabloid', name: 'Tabloid', w: 11, h: 17 },
    { id: 'a4', name: 'A4', w: 8.27, h: 11.69 },
    { id: 'a3', name: 'A3', w: 11.69, h: 16.54 },
    { id: '12x18', name: '12 x 18 in', w: 12, h: 18 },
  ];
  const INSERT = { w: 2.5, h: 3.5, bleed: 0.125, gap: 0.125, perSheet: 9 };

  // SAMPLE: the last export and the output folder
  const OUT_DIR = '~/Documents/Pokemon Inserts/SSP-PRE';
  const LAST_EXPORT = { file: 'SSP-PRE_inserts.pdf', pages: 36, date: 'Dec 1, 2026 14:20', sheet: 'Letter', mode: 'Home print' };

  const byCode = Object.fromEntries(SETS.map((s) => [s.code, s]));
  const fmtDate = (iso) => new Date(iso + 'T12:00:00').toLocaleDateString('en-US', { month: 'short', day: 'numeric', year: 'numeric' });

  // ---- checks: the figures the screen shows must agree ----
  const sel = SELECTED.map((c) => byCode[c]);
  const total = sel.reduce((a, s) => a + s.cards, 0);
  const sheets = Math.ceil(total / INSERT.perSheet);
  const lastFilled = total - (sheets - 1) * INSERT.perSheet;
  console.assert(total === 322, 'selected cards sum to 322', total);
  console.assert(sheets === 36, 'ceil(322 / 9) = 36 sheets', sheets);
  console.assert(lastFilled === 7 && INSERT.perSheet - lastFilled === 2, 'sheet 36: 7 filled, 2 empty', lastFilled);
  console.assert(LAST_EXPORT.pages === sheets, 'last export page count matches the sheet count');
  const seriesCounts = SERIES.map((s) => SETS.filter((x) => x.series === s).length);
  console.assert(seriesCounts[0] === 8 && seriesCounts[1] === 4 && seriesCounts[0] + seriesCounts[1] === SETS.length, 'series 8 + 4 = 12');
  const shares = sel.map((s) => Math.round((s.cards / total) * 1000) / 10);
  console.assert(shares[0] === 59.3 && shares[1] === 40.7 && Math.round((shares[0] + shares[1]) * 10) === 1000, 'shares 59.3% + 40.7% = 100.0%', shares);
  for (const s of SERIES) {
    const d = SETS.filter((x) => x.series === s).map((x) => x.date);
    console.assert(d.every((v, i) => i === 0 || d[i - 1] > v), 'release dates in order within ' + s);
  }
  console.assert(Math.floor(191 / 9) === 21 && 191 % 9 === 2, 'SSP ends at pocket 2 of sheet 22');

  window.SAMPLE = { SETS, SERIES, SELECTED, NAMES, SHEETS, INSERT, OUT_DIR, LAST_EXPORT, byCode, fmtDate };
})();
