// Pokemon Inserts interface: routing, job state and every block, rendered from data.js.
// Desktop actions (folder picker, open, reveal, the render pipeline) sit behind `adapter`, so the same
// screens can run in the Dioxus desktop app and in a web build.
(() => {
  const D = window.SAMPLE;
  const I = D.INSERT;
  const $ = (s, r = document) => r.querySelector(s);
  const esc = (v) => String(v).replace(/[&<>"']/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' })[c]);
  const int = (n) => n.toLocaleString('en-US');
  const pad3 = (n) => String(n).padStart(3, '0');
  const reduce = matchMedia('(prefers-reduced-motion: reduce)');
  const T = 180, EASE = 'cubic-bezier(0.2, 0, 0, 1)';
  const anim = (el, kf, o = {}) => { if (el && !reduce.matches) el.animate(kf, { duration: T, easing: EASE, ...o }); };
  const animAll = (sel, kf, o) => document.querySelectorAll(sel).forEach((el) => anim(el, kf, o));

  const svg = (d) => `<svg viewBox="0 0 16 16" fill="none" stroke="currentColor" stroke-width="1.5" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true">${d}</svg>`;
  const ICON = {
    sets: svg('<rect x="2.5" y="4.5" width="8" height="10" rx="1.5"/><path d="M5.5 2h7A1.5 1.5 0 0 1 14 3.5V11"/>'),
    order: svg('<path d="M7 4h7M7 8h7M7 12h7M2.5 3h1v3M2.5 10.5c0-.8 2-.8 2 0 0 .7-2 1.5-2 2.5h2"/>'),
    style: svg('<path d="M2.5 4h11M2.5 8h11M2.5 12h11"/><path d="M5 2.5v3M10.5 6.5v3M7 10.5v3"/>'),
    printing: svg('<path d="M4.5 6V2.5h7V6M4.5 11.5h-2v-5h11v5h-2"/><path d="M4.5 9.5h7v4h-7z"/>'),
    files: svg('<path d="M2 4.5A1.5 1.5 0 0 1 3.5 3h3L8 4.5h4.5A1.5 1.5 0 0 1 14 6v5.5a1.5 1.5 0 0 1-1.5 1.5h-9A1.5 1.5 0 0 1 2 11.5z"/>'),
    menu: svg('<path d="M2.5 4.5h11M2.5 8h11M2.5 11.5h11"/>'),
    close: svg('<path d="M4 4l8 8M12 4l-8 8"/>'),
    prev: svg('<path d="M10 3.5 5.5 8l4.5 4.5"/>'),
    next: svg('<path d="M6 3.5 10.5 8 6 12.5"/>'),
    alert: svg('<circle cx="8" cy="8" r="6"/><path d="M8 5v3.5M8 11h0"/>'),
    pdf: svg('<path d="M4 1.5h5.5L12.5 4.5v10h-8.5z"/><path d="M9.5 1.5v3h3M6 9.5h4.5M6 12h3"/>'),
    activity: svg('<path d="M1.5 8h3l2-4.5 3 9 2-4.5h3"/>'),
  };

  const ROUTES = [
    { id: 'sets', label: 'Sets', icon: 'sets' },
    { id: 'order', label: 'Order', icon: 'order' },
    { id: 'style', label: 'Insert style', icon: 'style' },
    { id: 'printing', label: 'Printing', icon: 'printing' },
    { id: 'files', label: 'Files', icon: 'files' },
  ];
  const SORTS = { set: 'Set, then number', name: 'Card name', dex: 'Pokedex number' };

  // ---- state (a ?demo=empty|loading|error query shows those states) ----
  const demo = new URLSearchParams(location.search).get('demo');
  const S = {
    route: 'sets',
    selected: demo === 'empty' ? [] : [...D.SELECTED],
    exported: [...D.SELECTED],
    sort: 'set', newestFirst: false, cutStack: false,
    blur: 8, showName: true, showSet: true,
    mode: 'home', sheet: 'letter', noHGap: false, noVGap: false, noGutter: false, bothGutters: false,
    marks: { crop: true, reg: false, bars: false, slug: false },
    savePngs: false, outDir: D.OUT_DIR,
    lastExport: demo === 'empty' ? null : { ...D.LAST_EXPORT, files: [D.LAST_EXPORT.file] },
    sheetIdx: 0, card: 0, pageTab: 'sheet',
    setList: demo === 'loading' ? 'loading' : demo === 'error' ? 'error' : 'loaded',
    preview: demo === 'loading' ? 'loading' : demo === 'error' ? 'error' : 'ready',
    url: '', urlError: '',
    picker: null, listOpen: false, gen: null, dialog: null,
    activityOpen: false, snack: null, menuOpen: false,
    activity: [
      { t: '14:18', msg: 'Set list loaded · 12 sets' },
      { t: '14:19', msg: 'Fetching card list for Surging Sparks…' },
      { t: '14:19', msg: 'Fetching card list for Prismatic Evolutions…' },
      { t: '14:20', msg: 'Rendered 322 of 322 inserts' },
      { t: '14:20', msg: 'Saved SSP-PRE_inserts.pdf' },
    ],
  };

  // platform adapter: the desktop app wires these to rfd, open and reveal; a web build swaps them
  const adapter = {
    pickFolder: () => (S.outDir === D.OUT_DIR ? '~/Desktop/Binder inserts' : D.OUT_DIR),
    openPdf: (f) => toast(`Opening ${f}`),
    reveal: () => toast(`Showing the folder in ${/Win/.test(navigator.platform) ? 'Explorer' : 'Finder'}`),
  };
  const fileManager = /Win/.test(navigator.platform) ? 'Explorer' : 'Finder';

  // ---- the job, computed from the selection and the order settings ----
  const setInfo = (c) => D.byCode[c];
  const orderedSets = () => S.selected.map(setInfo).sort((a, b) => (S.newestFirst ? b.date.localeCompare(a.date) : a.date.localeCompare(b.date)));
  function layoutFor(n, cut) {
    const sn = Math.ceil(n / I.perSheet), sheets = [];
    for (let s = 0; s < sn; s++) {
      const pockets = [];
      for (let p = 0; p < I.perSheet; p++) { const idx = cut ? p * sn + s : s * I.perSheet + p; pockets.push(idx < n ? idx : null); }
      sheets.push(pockets);
    }
    return sheets;
  }
  // the cut & stack check from the plan: sheet 1 reads 1, 37, 73, 109, 145, 181, 217, 253, 289
  console.assert(layoutFor(322, true)[0].map((i) => i + 1).join() === '1,37,73,109,145,181,217,253,289', 'cut & stack sheet 1');
  console.assert(layoutFor(322, false)[35].filter((i) => i === null).length === 2, 'sheet 36 has 2 empty pockets');

  let job;
  function computeJob() {
    let cards = [];
    for (const s of orderedSets()) for (let n = 1; n <= s.cards; n++) cards.push({ set: s.code, setName: s.name, num: n, of: s.cards, name: D.NAMES[`${s.code}-${n}`] || null });
    if (S.sort === 'name') cards = [...cards.filter((c) => c.name).sort((a, b) => a.name.localeCompare(b.name)), ...cards.filter((c) => !c.name)];
    const sheets = layoutFor(cards.length, S.cutStack);
    const pos = [];
    sheets.forEach((pk, s) => pk.forEach((idx, p) => { if (idx !== null) pos[idx] = [s, p]; }));
    const n = cards.length;
    console.assert(n === S.selected.reduce((a, c) => a + setInfo(c).cards, 0), 'card total equals the sum of the set rows');
    job = { cards, sheets, pos, n, sn: sheets.length };
    S.sheetIdx = Math.max(0, Math.min(S.sheetIdx, job.sn - 1));
    S.card = Math.max(0, Math.min(S.card, n - 1));
  }
  const empties = () => job.sheets.map((pk, s) => [s, pk.filter((x) => x === null).length]).filter(([, e]) => e);
  const selectionChanged = () => [...S.selected].sort().join() !== [...S.exported].sort().join();
  function geom() {
    const sh = S.mode === 'home' ? D.SHEETS[0] : D.SHEETS.find((x) => x.id === S.sheet);
    const gx = S.mode === 'home' ? (S.noHGap ? 0 : I.gap) : (S.noGutter ? 0 : I.gap);
    const gy = S.mode === 'home' ? (S.noVGap ? 0 : I.gap) : (S.noGutter ? 0 : I.gap);
    const gw = 3 * I.w + 2 * gx, gh = 3 * I.h + 2 * gy;
    return { sh, gx, gy, gw, gh, x0: (sh.w - gw) / 2, y0: (sh.h - gh) / 2 };
  }
  const sheetLabel = () => { const g = geom(); return `${g.sh.name} ${g.sh.w} x ${g.sh.h} in`; };
  const summaryLine = () => `${S.mode === 'home' ? 'Home print' : 'Print shop'} · ${sheetLabel()} · 3x3 pockets · ${job.sn} sheets${S.mode === 'shop' ? ' · 0.125 in bleed' : ''}`;
  const styleParts = () => (S.showName && S.showSet ? 'name + set' : S.showName ? 'name' : S.showSet ? 'set' : 'number only');

  // ---- small builders ----
  const btn = (k, label, { act, cls = '', attrs = '', icon = '' } = {}) => `<button type="button" class="btn ${cls}" data-k="${k}" ${act ? `data-act="${act}"` : ''} ${attrs}>${icon}${label}</button>`;
  const iconBtn = (k, icon, label, act, attrs = '') => `<button type="button" class="btn icon" data-k="${k}" data-act="${act}" aria-label="${esc(label)}" title="${esc(label)}" ${attrs}>${ICON[icon]}</button>`;
  const toggle = (k, bind, title, desc, { checked, disabled } = {}) => `
    <label class="switch-row${disabled ? ' disabled' : ''}">
      <span class="txt"><span class="t">${title}</span>${desc ? `<span class="d small" style="display:block">${desc}</span>` : ''}</span>
      <input class="toggle" type="checkbox" role="switch" data-k="${k}" data-bind="${bind}" ${checked ? 'checked' : ''} ${disabled ? 'disabled' : ''}>
    </label>`;
  const notice = '<span class="notice">Sample data</span>';

  // ---- top bar ----
  function renderTop() {
    $('#topbar-title').textContent = ROUTES.find((r) => r.id === S.route).label;
    $('#job').innerHTML = job.n
      ? `<span class="job-title" title="${esc(orderedSets().map((s) => s.name).join(' + '))}">${esc(orderedSets().map((s) => s.name).join(' + '))}</span><span class="pill count-pill num">${int(job.n)} cards · ${job.sn} sheets</span>`
      : '<span class="job-title">No sets chosen</span><span class="pill count-pill num">0 cards</span>';
    renderGen();
  }
  function renderGen() {
    const g = S.gen;
    $('#gen').innerHTML = (g
      ? `<button type="button" class="btn primary" data-k="gen" aria-disabled="true" aria-label="Rendering ${g.n} of ${g.total} inserts"><span class="gen-fill" style="width:${((g.n / g.total) * 100).toFixed(1)}%"></span><span class="num">Rendering ${g.n} of ${g.total}</span></button>${btn('gen-cancel', 'Cancel', { act: 'cancel', cls: 'text on-frame' })}`
      : `<button type="button" class="btn primary" data-k="gen" data-act="generate" ${job.n ? '' : 'aria-disabled="true" title="Choose at least one set"'}><span class="btn-row">${ICON.pdf}<span><span class="long">Generate </span>PDF</span></span></button>`)
      + iconBtn('act-open', 'activity', 'Show activity', 'activity', `aria-expanded="${S.activityOpen}"`);
  }

  // ---- drawer ----
  function navSummary(id) {
    if (id === 'sets') return S.selected.length ? orderedSets().map((s) => s.code).join(', ') : 'No sets';
    if (id === 'order') return S.cutStack ? 'Cut & stack' : S.newestFirst ? `${SORTS[S.sort]} · newest first` : SORTS[S.sort];
    if (id === 'style') return `Blur ${S.blur} px · ${styleParts()}`;
    if (id === 'printing') return `${S.mode === 'home' ? 'Home' : 'Print shop'} · ${geom().sh.name}${S.mode === 'shop' && S.noGutter ? ' · no gutter' : ''}`;
    return S.savePngs ? 'PDF + PNGs' : 'PDF only';
  }
  function buildNav() {
    $('#nav').insertAdjacentHTML('beforeend', ROUTES.map((r) => `<a class="nav-item" href="#/${r.id}" data-route="${r.id}" data-k="nav-${r.id}">${ICON[r.icon]}<span class="label">${r.label}</span><span class="summary"></span></a>`).join(''));
    $('#menu-btn').innerHTML = ICON.menu;
    $('#menu-close').innerHTML = ICON.close;
  }
  function renderDrawer() {
    document.querySelectorAll('.nav-item').forEach((a) => {
      const on = a.dataset.route === S.route;
      a.toggleAttribute('aria-current', on); if (on) a.setAttribute('aria-current', 'page');
      a.querySelector('.summary').textContent = navSummary(a.dataset.route);
    });
    placeNavIndicator();
    $('#drawer-pmap').innerHTML = pmapHTML(false, 'd');
    $('#drawer').classList.toggle('open', S.menuOpen);
    $('#menu-btn').setAttribute('aria-expanded', String(S.menuOpen));
  }
  function placeNavIndicator() {
    const a = $(`.nav-item[data-route="${S.route}"]`);
    if (a) { const ind = $('#nav-indicator'); ind.style.transform = `translateY(${a.offsetTop}px)`; ind.style.height = `${a.offsetHeight}px`; }
  }

  // ---- Pocket map (signature) ----
  function pmapHTML(lg, k) {
    if (!job.n) return `<div class="pmap${lg ? ' lg' : ''}"><div class="pmap-head"><span class="t">No sheets yet</span></div><div class="pmap-grid" style="outline-color:transparent">${'<div class="pmap-cell empty-pocket">-</div>'.repeat(9)}</div></div>`;
    const pk = job.sheets[S.sheetIdx];
    const cells = pk.map((idx, p) => (idx === null ? '<div class="pmap-cell empty-pocket" aria-label="Empty pocket">-</div>' : `<div class="pmap-cell${p === 0 ? ' first' : ''}"><b>${idx + 1}</b></div>`)).join('');
    const note = lg ? `<p class="pmap-note">${S.cutStack ? `Cut & stack: each of 9 piles holds ${job.sn} inserts in order` : 'Reading order: left to right, top to bottom'}</p>` : '';
    return `<div class="pmap${lg ? ' lg' : ''}" data-sheetkeys>
      <div class="pmap-head"><span class="t num">Sheet ${S.sheetIdx + 1} of ${job.sn}</span>${sheetNav(`pm-${k}`, false)}</div>
      <div class="pmap-grid" role="img" aria-label="Pockets on sheet ${S.sheetIdx + 1}: ${pk.map((i) => (i === null ? 'empty' : i + 1)).join(', ')}">${cells}</div>${note}</div>`;
  }
  const sheetNav = (k, label = true) => `<span class="sheet-nav">${iconBtn(`${k}-prev`, 'prev', 'Previous sheet', 'prev', S.sheetIdx === 0 ? 'disabled' : '')}${label ? `<span class="mono">Sheet ${S.sheetIdx + 1} of ${job.sn}</span>` : ''}${iconBtn(`${k}-next`, 'next', 'Next sheet', 'next', S.sheetIdx >= job.sn - 1 ? 'disabled' : '')}</span>`;

  // ---- title row ----
  function finding() {
    if (S.route === 'sets') {
      if (S.setList === 'loading') return '<span class="skel" style="width:280px"></span>';
      if (!job.n) return 'No sets chosen yet';
      const e = empties();
      const tail = !e.length ? 'every pocket is filled' : e.length === 1 ? `sheet ${e[0][0] + 1} has ${e[0][1]} empty pocket${e[0][1] > 1 ? 's' : ''}` : `${e.reduce((a, [, x]) => a + x, 0)} empty pockets across sheets ${e[0][0] + 1}-${e[e.length - 1][0] + 1}`;
      return `${int(job.n)} cards fill ${job.sn} sheets; ${tail}.`;
    }
    if (S.route === 'order') return S.cutStack ? `Cut & stack: each of 9 piles holds ${job.sn} inserts in order.` : `${S.newestFirst ? 'Newest' : 'Oldest'} set first, 9 cards per sheet in reading order.`;
    if (S.route === 'style') return `Number centred, ${styleParts()}, background blur ${S.blur} px.`;
    if (S.route === 'printing') return summaryLine();
    return `${S.savePngs ? `PDF and ${int(job.n)} PNGs` : 'PDF only'}, saved to the folder below.`;
  }
  function renderTitle() {
    const r = ROUTES.find((x) => x.id === S.route);
    const warn = S.route === 'sets' && selectionChanged() && S.lastExport ? `<span class="pill warn">Selection changed: regenerate to apply</span>${btn('revert-t', 'Revert selection', { act: 'revert', cls: 'text' })}` : '';
    const actions = S.route === 'sets' ? `<div class="title-actions">${btn('choose-t', 'Choose sets', { act: 'picker' })}</div>` : '';
    $('#title').innerHTML = `<div class="title-row"><div><div class="h1-row"><h1 id="view-title">${r.label}</h1>${warn}</div><p class="sub"><span class="muted">${finding()}</span>${notice}</p></div>${actions}</div>`;
  }

  // ---- panes ----
  function setsPane() {
    let list;
    if (S.setList === 'loading') list = `<p class="muted">Fetching set list from Limitless TCG…</p>${'<div class="skel-row"><span class="skel" style="width:40px"></span><span class="skel" style="flex:1"></span><span class="skel" style="width:32px"></span></div>'.repeat(3)}`;
    else if (S.setList === 'error') list = `<div class="error-box">${ICON.alert}<span>Couldn't reach Limitless TCG. You can still paste a set URL.</span>${btn('retry-list', 'Retry set list', { act: 'retry-list', cls: 'text' })}</div>`;
    else if (!job.n) list = `<div class="empty"><p>No sets chosen yet. Choose sets to start a binder.</p>${btn('choose-e', 'Choose sets', { act: 'picker' })}</div>`;
    else {
      const sets = orderedSets();
      const colors = ['var(--chart-1)', 'var(--chart-3)', 'var(--chart-2)'];
      const col = (i) => colors[i] || 'var(--chart-muted)';
      list = sets.map((s) => `<div class="set-row" data-row="${s.code}"><span class="code">${s.code}</span><span class="name">${esc(s.name)}<span class="date num">${D.fmtDate(s.date)}</span></span><span class="count">${int(s.cards)}</span>${iconBtn(`rm-${s.code}`, 'close', `Remove ${s.name}`, `remove:${s.code}`, 'class="btn icon danger"').replace('class="btn icon" ', '')}</div>`).join('')
        + `<div class="total-row"><span>Total</span><span class="num">${int(job.n)} cards</span></div>`
        + `<div class="share" role="img" aria-label="Share of cards: ${sets.map((s) => `${s.code} ${((s.cards / job.n) * 100).toFixed(1)}%`).join(', ')}">${sets.map((s, i) => `<span style="flex:${s.cards} 0 0;background:${col(i)}"></span>`).join('')}</div>`
        + `<div class="legend">${sets.map((s, i) => `<span><i style="background:${col(i)}"></i>${s.code} <span class="num">${int(s.cards)}</span> · <span class="num">${((s.cards / job.n) * 100).toFixed(1)}%</span></span>`).join('')}</div>`;
    }
    const status = S.setList === 'loaded' ? `<div class="status-line"><span class="pill pos">Set list loaded · ${D.SETS.length} sets</span></div>` : '';
    return `<div class="pane-section"><h2>Chosen sets</h2><div class="well">${list}${status}</div></div>
      <div class="pane-section"><h2>Add by link</h2><div class="well">
        <div class="field"><label for="url" class="visually-hidden">Limitless TCG set URL</label>
          <div class="inline-field"><div class="ctl tall${S.urlError ? ' invalid' : ''}"><input id="url" type="url" inputmode="url" data-k="url" placeholder="Paste a Limitless TCG set URL" value="${esc(S.url)}" ${S.urlError ? 'aria-invalid="true" aria-describedby="url-err"' : ''}></div>${btn('add-url', 'Add set', { act: 'add-url' })}</div>
          ${S.urlError ? `<p class="helper error" id="url-err">${esc(S.urlError)}</p>` : '<p class="helper">For example limitlesstcg.com/cards/SSP</p>'}
        </div></div></div>`;
  }
  function orderPane() {
    return `<div class="pane-section"><h2>Print order</h2><div class="well">
      <div class="field"><label for="sort">Sort by</label><div class="ctl select"><select id="sort" data-k="sort" data-bind="sort">${Object.entries(SORTS).map(([v, l]) => `<option value="${v}" ${S.sort === v ? 'selected' : ''}>${l}</option>`).join('')}</select></div></div>
      ${toggle('t-newest', 'newestFirst', 'Newest sets first', `${S.selected.length > 1 ? `${esc(orderedSets()[orderedSets().length - 1].name)} would print first` : 'Puts the latest release at the front'}`, { checked: S.newestFirst })}
      ${toggle('t-cut', 'cutStack', 'Cut &amp; stack order', 'Cut the stack once, and each pile is already in order', { checked: S.cutStack })}
    </div></div>
    <div class="pane-section"><h2>Pocket map</h2>${pmapHTML(true, 'o')}</div>`;
  }
  function stylePane() {
    const pct = (S.blur / 30) * 100;
    return `<div class="pane-section"><h2>Insert look</h2><div class="well">
      <div class="field"><div class="range-head"><label for="blur" class="label">Background blur</label><span class="num" id="blur-val">${S.blur} px</span></div>
        <div class="range"><span class="range-track"></span><span class="range-fill" style="width:calc((100% - 20px) * ${pct / 100})"></span><input id="blur" type="range" min="0" max="30" step="1" value="${S.blur}" data-k="blur" data-bind="blur" aria-valuetext="${S.blur} px"></div>
        <div class="range-ends"><span>0</span><span>30 px</span></div></div>
      ${toggle('t-name', 'showName', 'Show card name', 'Printed under the number', { checked: S.showName })}
      ${toggle('t-set', 'showSet', 'Show set name', "Printed at the insert's foot", { checked: S.showSet })}
    </div></div>`;
  }
  function printingPane() {
    const seg = `<div class="seg" role="radiogroup" aria-label="Output">${[['home', 'Home print'], ['shop', 'Print shop']].map(([v, l]) => `<button type="button" role="radio" aria-checked="${S.mode === v}" tabindex="${S.mode === v ? 0 : -1}" data-k="mode-${v}" data-act="mode:${v}">${l}</button>`).join('')}</div>`;
    const sheet = S.mode === 'home'
      ? `<div class="field"><span class="label">Paper</span><p class="muted">Letter 8.5 x 11 in</p></div>
         <p class="label" style="margin-top:12px;font-weight:500">Spacing between inserts</p>
         ${toggle('t-hgap', 'noHGap', 'No horizontal gap', 'Columns touch', { checked: S.noHGap })}
         ${toggle('t-vgap', 'noVGap', 'No vertical gap', 'Rows touch', { checked: S.noVGap })}`
      : `<div class="field"><label for="sheet-size">Sheet size</label><div class="ctl select"><select id="sheet-size" data-k="sheet-size" data-bind="sheet">${D.SHEETS.map((s) => `<option value="${s.id}" ${S.sheet === s.id ? 'selected' : ''}>${s.name}${s.id === '12x18' ? '' : ` (${s.w} x ${s.h} in)`}</option>`).join('')}</select></div></div>
         ${toggle('t-gutter', 'noGutter', 'No gutter', 'Inserts share cut lines, so the shop cuts once between them', { checked: S.noGutter })}
         ${toggle('t-both', 'bothGutters', `Also export a version ${S.noGutter ? 'with' : 'without'} gutter`, 'Two PDFs, so the shop can pick', { checked: S.bothGutters })}`;
    const marks = S.mode === 'home'
      ? toggle('m-crop', 'marks.crop', 'Crop marks', 'Short lines at each trim edge', { checked: S.marks.crop })
      : [['crop', 'Crop marks', 'Short lines at each trim edge'], ['reg', 'Registration targets', 'Targets for lining up the colour plates'], ['bars', 'CMYK color bar', 'Four swatches for the press check'], ['slug', 'Slug line', 'Job name and date printed outside the trim']].map(([m, t, d]) => toggle(`m-${m}`, `marks.${m}`, t, d, { checked: S.marks[m] })).join('');
    return `<div class="pane-section"><h2>Output</h2><div class="well">${seg}<p class="helper" style="margin-top:4px">${summaryLine()}</p></div></div>
      <div class="pane-section"><h2>Sheet</h2><div class="well">${sheet}</div></div>
      <div class="pane-section"><h2>Marks</h2><div class="well">${marks}</div></div>
      <div class="pane-section only-rail"><h2>Pocket map</h2>${pmapHTML(true, 'p')}</div>`;
  }
  function filesPane() {
    const le = S.lastExport;
    const last = le
      ? le.files.map((f) => `<div class="file-row"><span style="min-width:0"><span class="mono" style="display:block;overflow:hidden;text-overflow:ellipsis">${esc(f)}</span><span class="meta num">${le.pages} pages · ${esc(le.sheet)} · ${esc(le.date)}</span></span></div>`).join('')
        + `<div class="inline-field" style="margin-top:4px">${le.files.length === 1 ? btn('open-f', 'Open PDF', { act: 'open' }) : ''}${btn('reveal-f', `Show in ${fileManager}`, { act: 'reveal' })}</div>`
      : '<div class="empty"><p>No PDF yet. Generate PDF to save one here.</p></div>';
    return `<div class="pane-section"><h2>Save to</h2><div class="well">
        <div class="field"><label for="outdir">Folder</label><div class="inline-field"><div class="ctl tall"><input id="outdir" readonly value="${esc(S.outDir)}" data-k="outdir"></div>${btn('change-dir', 'Change…', { act: 'change-dir' })}</div></div>
        ${toggle('t-png', 'savePngs', 'Also save each insert as a PNG', `${int(job.n)} PNG files beside the PDF`, { checked: S.savePngs })}
      </div></div>
      <div class="pane-section"><h2>Last export</h2><div class="well">${last}</div></div>`;
  }
  const PANES = { sets: setsPane, order: orderPane, style: stylePane, printing: printingPane, files: filesPane };
  function renderPane() {
    const p = $('#pane');
    p.setAttribute('aria-label', `${ROUTES.find((r) => r.id === S.route).label} settings`);
    p.innerHTML = PANES[S.route]();
  }

  // ---- insert (native component) ----
  const cardLabel = (c) => `${c.set} ${pad3(c.num)}`;
  function insertHTML(idx) {
    const c = job.cards[idx];
    const names = [S.showName ? `<span>${c.name ? esc(c.name) : '<span class="muted">-</span>'}</span>` : '', S.showSet ? `<span>${esc(c.setName)}</span>` : ''].join('');
    return `<div class="insert" role="img" aria-label="Insert ${cardLabel(c)}${c.name ? ` ${esc(c.name)}` : ''}"><div class="no">${pad3(c.num)}</div>${names ? `<div class="names">${names}</div>` : ''}<div class="trim"></div></div>`;
  }
  function renderInsert() {
    const el = $('#insert-card');
    const head = '<div class="card-head"><h2 id="insert-title">Insert</h2></div>';
    if (!job.n) { el.innerHTML = `${head}<div class="preview-state" style="flex:1;aspect-ratio:auto;margin-top:12px"><p>Choose a set to preview an insert.</p></div>`; return; }
    const c = job.cards[S.card];
    const [s, p] = job.pos[S.card];
    const options = S.listOpen ? `<div class="listbox" role="listbox" id="card-list" aria-label="Cards">${job.cards.map((x, i) => `<div class="opt" role="option" tabindex="-1" data-k="opt-${i}" data-act="pick-card:${i}" aria-selected="${i === S.card}"><span class="thumb-mini">${x.num}</span><span class="lab"><span class="mono">${cardLabel(x)}</span> ${x.name ? esc(x.name) : '<span class="muted">-</span>'}</span></div>`).join('')}</div>` : '';
    let well;
    if (S.preview === 'loading') well = '<div class="preview-state"><p>Rendering insert…</p></div>';
    else if (S.preview === 'error') well = `<div class="preview-state"><p>Couldn't render this insert.</p>${btn('retry-r', 'Retry', { act: 'retry-render', cls: 'text' })}</div>`;
    else well = insertHTML(S.card);
    el.innerHTML = `${head}
      <div class="selector"><button type="button" class="picker-btn" data-k="card-picker" data-act="toggle-list" aria-haspopup="listbox" aria-expanded="${S.listOpen}" aria-label="Preview card: ${cardLabel(c)}"><span class="thumb-mini">${c.num}</span><span class="lab"><span class="mono">${cardLabel(c)}</span> ${c.name ? esc(c.name) : ''}</span></button>${options}</div>
      <div class="preview-well">${well}</div>
      <div class="notes"><p class="small muted">Dashed line = trim. Everything outside it is bleed.</p><p class="small muted">Background blur ${S.blur} px</p></div>
      <dl class="kv"><div><dt>Card</dt><dd class="mono">${c.set} ${pad3(c.num)}/${c.of}</dd></div><div><dt>Name</dt><dd>${c.name ? esc(c.name) : '<span class="muted">-</span>'}</dd></div><div><dt>Set</dt><dd>${esc(c.setName)}</dd></div><div><dt>Lands in</dt><dd class="num">Sheet ${s + 1}, pocket ${p + 1}</dd></div></dl>
      <div class="card-foot">${btn('enlarge-c', 'View larger', { act: `enlarge:${S.card}` })}</div>`;
  }

  // ---- sheet page (native component) ----
  function pageHTML(si, { interactive = true, labels = true, marks = true } = {}) {
    const g = geom(), W = g.sh.w, H = g.sh.h;
    const px = (v) => `${((v / W) * 100).toFixed(3)}%`, py = (v) => `${((v / H) * 100).toFixed(3)}%`;
    const pk = job.sheets[si];
    let h = `<div class="page" style="aspect-ratio:${W} / ${H};overflow:hidden">`;
    pk.forEach((idx, p) => {
      const x = g.x0 + (p % 3) * (I.w + g.gx), y = g.y0 + Math.floor(p / 3) * (I.h + g.gy);
      const pos = `left:${px(x)};top:${py(y)};width:${px(I.w)};height:${py(I.h)}`;
      if (idx === null) { h += `<div class="mini empty-pocket" style="${pos}">${labels ? '<span>-</span>' : ''}</div>`; return; }
      const c = job.cards[idx];
      const inner = labels ? `<b>${pad3(c.num)}</b><span>${c.set}</span>` : '';
      h += interactive ? `<button type="button" class="mini" style="${pos}" data-k="mini-${p}" data-act="enlarge:${idx}" title="${cardLabel(c)}${c.name ? ` ${esc(c.name)}` : ''}" aria-label="View ${cardLabel(c)} larger">${inner}</button>` : `<div class="mini" style="${pos}">${inner}</div>`;
    });
    if (marks && S.mode === 'shop') {
      const m = Math.min(g.x0, g.y0);
      const tick = Math.min(0.25, m - 0.06);
      if (S.marks.crop && tick > 0.05) {
        const xs = [], ys = [];
        for (let c = 0; c < 3; c++) { const x = g.x0 + c * (I.w + g.gx); xs.push(x, x + I.w); }
        for (let r = 0; r < 3; r++) { const y = g.y0 + r * (I.h + g.gy); ys.push(y, y + I.h); }
        [...new Set(xs)].forEach((x) => { h += `<i class="crop" style="left:${px(x)};top:${py(g.y0 - 0.06 - tick)};width:1px;height:${py(tick)}"></i><i class="crop" style="left:${px(x)};top:${py(g.y0 + g.gh + 0.06)};width:1px;height:${py(tick)}"></i>`; });
        [...new Set(ys)].forEach((y) => { h += `<i class="crop" style="top:${py(y)};left:${px(g.x0 - 0.06 - tick)};height:1px;width:${px(tick)}"></i><i class="crop" style="top:${py(y)};left:${px(g.x0 + g.gw + 0.06)};height:1px;width:${px(tick)}"></i>`; });
      }
      if (S.marks.reg && g.x0 > 0.3) h += `<i class="reg" style="left:${px(g.x0 / 2)};top:50%"></i><i class="reg" style="left:${px(W - g.x0 / 2)};top:50%"></i>`;
      if (S.marks.bars && g.y0 > 0.25) h += `<span class="bar" style="left:50%;transform:translateX(-50%);top:${py(g.y0 + g.gh + (g.y0 - 0.1) / 2)}"><i style="background:var(--cmyk-c)"></i><i style="background:var(--cmyk-m)"></i><i style="background:var(--cmyk-y)"></i><i style="background:var(--cmyk-k)"></i></span>`;
      if (S.marks.slug && g.y0 > 0.35) h += `<span class="slug" style="left:${px(g.x0)};top:${py(g.y0 / 2 - 0.08)}">${orderedSets().map((s) => s.code).join('-')} · sheet ${si + 1} of ${job.sn}</span>`;
    }
    return `${h}</div>`;
  }
  function renderSheets() {
    const el = $('#sheets-card');
    if (!job.n) { el.innerHTML = '<div class="card-head"><h2 id="sheets-title">Sheets</h2></div><div class="preview-state" style="flex:1;aspect-ratio:auto;margin-top:12px"><p>Choose a set to lay out sheets.</p></div>'; return; }
    const head = `<div class="card-head"><h2 id="sheets-title">Sheets</h2>${sheetNav('sh')}</div>`;
    const tabs = `<div class="tabs" role="tablist" aria-label="Sheet view">${[['sheet', 'Sheet'], ['all', 'All sheets']].map(([v, l]) => `<button type="button" role="tab" id="tab-${v}" aria-selected="${S.pageTab === v}" aria-controls="tp-${v}" tabindex="${S.pageTab === v ? 0 : -1}" data-k="tab-${v}" data-act="tab:${v}">${l}</button>`).join('')}<span class="tab-indicator" id="tab-ind"></span></div>`;
    let body;
    if (S.preview === 'loading') body = '<div class="preview-state" style="aspect-ratio:17 / 22;margin-top:12px"><p>Laying out sheets…</p></div>';
    else if (S.pageTab === 'sheet') {
      const pk = job.sheets[S.sheetIdx];
      const idxs = pk.filter((x) => x !== null);
      const filled = idxs.length;
      const cs = idxs.map((i) => job.cards[i]);
      const contiguous = idxs.every((v, i) => i === 0 || v === idxs[i - 1] + 1);
      const sets = [...new Set(cs.map((c) => c.set))];
      const range = contiguous ? sets.map((code) => { const n = cs.filter((c) => c.set === code).map((c) => c.num); return `${code} ${pad3(n[0])}${n.length > 1 ? `-${pad3(n[n.length - 1])}` : ''}`; }).join(', ') : 'Mixed (cut & stack)';
      body = `<div id="tp-sheet" role="tabpanel" aria-labelledby="tab-sheet" style="padding-top:12px" data-sheetkeys><div class="page-wrap">${pageHTML(S.sheetIdx)}</div>
        <p class="page-caption">${S.mode === 'home' ? 'Home print' : 'Print shop'} · ${sheetLabel()} · 3x3 pockets</p>
        <dl class="kv"><div><dt>Cards</dt><dd class="mono">${range}</dd></div><div><dt>Pockets filled</dt><dd class="num">${filled} of 9</dd></div><div><dt>Empty pockets</dt><dd class="num">${9 - filled}</dd></div></dl></div>`;
    } else {
      body = `<div id="tp-all" role="tabpanel" aria-labelledby="tab-all"><div class="all-grid">${job.sheets.map((_, s) => `<button type="button" class="thumb" data-k="thumb-${s}" data-act="goto:${s}" aria-current="${s === S.sheetIdx}" aria-label="Sheet ${s + 1}">${pageHTML(s, { interactive: false, labels: false, marks: false })}<span class="small num">Sheet ${s + 1}</span></button>`).join('')}</div></div>`;
    }
    el.innerHTML = `${head}${tabs}${body}`;
  }
  let tabPos = null;
  function placeTabIndicator() {
    const t = $('.tabs [aria-selected="true"]'), ind = $('#tab-ind');
    if (!t || !ind) return;
    const to = { x: t.offsetLeft, w: t.offsetWidth };
    if (tabPos && (tabPos.x !== to.x) && !reduce.matches) {
      ind.style.transition = 'none'; ind.style.transform = `translateX(${tabPos.x}px)`; ind.style.width = `${tabPos.w}px`;
      void ind.offsetWidth; ind.style.transition = '';
    }
    ind.style.transform = `translateX(${to.x}px)`; ind.style.width = `${to.w}px`;
    tabPos = to;
  }

  // ---- overlays: set picker, export dialog, enlarge, activity; and the snackbar ----
  function pickerBody() {
    const f = S.picker.filter.trim().toLowerCase();
    const match = D.SETS.filter((s) => !f || s.name.toLowerCase().includes(f) || s.code.toLowerCase().includes(f));
    const counts = [['all', 'All', match.length], ...D.SERIES.map((x) => [x, x, match.filter((s) => s.series === x).length])];
    const cards = `<div class="counts" role="group" aria-label="Series">${counts.map(([v, l, n]) => `<button type="button" class="count-card" aria-pressed="${S.picker.series === v}" data-k="cc-${v}" data-act="series:${v}"><span class="l">${esc(l)}</span><span class="v">${n}</span></button>`).join('')}</div>`;
    const groups = D.SERIES.filter((x) => S.picker.series === 'all' || S.picker.series === x).map((x) => {
      const rows = match.filter((s) => s.series === x);
      if (!rows.length) return '';
      return `<div class="pick-group"><div class="group-head"><span>${esc(x)}</span><span>${btn(`sa-${x}`, 'Select all', { act: `series-all:${x}`, cls: 'text' })}${btn(`sn-${x}`, 'Select none', { act: `series-none:${x}`, cls: 'text' })}</span></div>
        ${rows.map((s) => `<label class="pick-row"><input class="check" type="checkbox" data-k="pk-${s.code}" data-pick="${s.code}" ${S.selected.includes(s.code) ? 'checked' : ''}><span class="n">${esc(s.name)}<span class="mono">${s.code}</span></span><span class="d">${D.fmtDate(s.date)}</span></label>`).join('')}</div>`;
    }).join('');
    const list = S.setList === 'loading' ? '<p class="muted">Loading sets from Limitless TCG…</p>'
      : S.setList === 'error' ? `<div class="error-box">${ICON.alert}<span>Couldn't load the set list. You can still paste a Limitless URL in Sets.</span>${btn('retry-pl', 'Retry', { act: 'retry-list', cls: 'text' })}</div>`
      : groups || '<div class="empty"><p>No sets match this filter.</p></div>';
    return cards + list;
  }
  function renderOverlays() {
    const o = $('#overlays');
    let h = '';
    if (S.picker) {
      h += `<div class="layer" data-layer="picker"><div class="dialog" role="dialog" aria-modal="true" aria-labelledby="pk-title">
        <div class="dialog-head"><h2 id="pk-title">Choose sets <span class="small muted num" id="pk-count">${S.selected.length} selected</span></h2>${iconBtn('pk-close', 'close', 'Close', 'close-picker')}</div>
        <div class="dialog-body" style="padding-bottom:0"><div class="filter-row"><div class="ctl"><label for="pk-filter" class="visually-hidden">Filter by name or code</label><input id="pk-filter" data-k="pk-filter" placeholder="Filter by name or code" value="${esc(S.picker.filter)}" autocomplete="off"></div>${btn('pk-clear', 'Clear selection', { act: 'clear-sel', cls: 'text' })}</div></div>
        <div class="dialog-body" id="pk-body">${pickerBody()}</div>
        <div class="dialog-foot">${btn('pk-done', 'Done', { act: 'close-picker', cls: 'primary' })}</div></div></div>`;
    }
    if (S.dialog === 'export' && S.lastExport) {
      const le = S.lastExport, many = le.files.length > 1;
      h += `<div class="layer" data-layer="export"><div class="dialog sm" role="dialog" aria-modal="true" aria-labelledby="ex-title">
        <div class="dialog-head"><h2 id="ex-title">${many ? 'Your PDFs are ready' : 'Your PDF is ready'} <span class="pill pos">Ready</span></h2>${iconBtn('ex-x', 'close', 'Close', 'close-dialog')}</div>
        <div class="dialog-body">${le.files.map((f) => `<div class="file-row"><span class="mono">${esc(f)}</span><span class="meta num">${le.pages} pages · ${esc(le.sheet)}</span></div>`).join('')}<p class="small muted" style="margin-top:8px">Saved in <span class="mono">${esc(S.outDir)}</span></p></div>
        <div class="dialog-foot">${btn('ex-close', 'Close', { act: 'close-dialog', cls: 'text' })}${btn('ex-reveal', `Show in ${fileManager}`, { act: 'reveal' })}${many ? '' : btn('ex-open', 'Open PDF', { act: 'open', cls: 'primary' })}</div></div></div>`;
    }
    if (S.dialog && S.dialog.enlarge !== undefined) {
      const c = job.cards[S.dialog.enlarge];
      h += `<div class="layer" data-layer="enlarge"><div class="dialog sm enlarge" role="dialog" aria-modal="true" aria-labelledby="en-title">
        <div class="dialog-head"><h2 id="en-title" class="mono">${cardLabel(c)}/${c.of}</h2>${iconBtn('en-x', 'close', 'Close', 'close-dialog')}</div>
        <div class="dialog-body"><div class="preview-well">${insertHTML(S.dialog.enlarge)}</div><p class="small muted" style="margin-top:8px">Sheet ${job.pos[S.dialog.enlarge][0] + 1}, pocket ${job.pos[S.dialog.enlarge][1] + 1} · dashed line = trim</p></div></div></div>`;
    }
    if (S.activityOpen) {
      h += `<aside class="activity" aria-label="Activity"><div class="dialog-head"><h2>Activity</h2>${iconBtn('ac-x', 'close', 'Close activity', 'activity')}</div>
        <ol>${[...S.activity].reverse().map((a, i) => `<li class="act-row${a.err ? ' err' : ''}"><time>${a.t}</time><span>${esc(a.msg)}</span>${a.err ? btn(`ac-retry-${i}`, 'Retry', { act: 'retry-art', cls: 'text' }) : '<span></span>'}</li>`).join('')}</ol></aside>`;
    }
    o.innerHTML = h;
  }
  let snackTimer = null;
  function toast(msg, { action, err } = {}) {
    S.snack = { msg, action, err };
    renderSnack(true);
    clearTimeout(snackTimer);
    if (!err) snackTimer = setTimeout(() => { if (!$('#snack').matches(':hover, :focus-within')) { S.snack = null; renderSnack(); } }, 6000);
  }
  function renderSnack(fresh) {
    const s = S.snack;
    $('#snack').innerHTML = s ? `<div class="snackbar">${s.err ? '<span class="pill neg">Failed</span>' : ''}<span class="msg">${esc(s.msg)}</span>${s.action ? btn('sn-act', s.action.label, { act: s.action.act, cls: 'text' }) : ''}${iconBtn('sn-x', 'close', 'Dismiss', 'dismiss-snack')}</div>` : '';
    if (fresh) anim($('.snackbar'), [{ opacity: 0, transform: 'translateX(-50%) translateY(8px)' }, { opacity: 1, transform: 'translateX(-50%) translateY(0)' }]);
  }
  function log(msg, err) { const d = new Date(); S.activity.push({ t: `${String(d.getHours()).padStart(2, '0')}:${String(d.getMinutes()).padStart(2, '0')}`, msg, err }); }

  // ---- render with focus kept on the same control ----
  let lastOrderKey = '', lastSheet = -1, lastRoute = '';
  function render({ skipPane = false } = {}) {
    const focusK = document.activeElement && document.activeElement.dataset ? document.activeElement.dataset.k : null;
    computeJob();
    renderTop(); renderDrawer(); renderTitle();
    if (!skipPane) renderPane();
    renderInsert(); renderSheets(); renderOverlays();
    placeTabIndicator();
    if (focusK) { const el = document.querySelector(`[data-k="${CSS.escape(focusK)}"]`); if (el && el !== document.activeElement) el.focus({ preventScroll: true }); }
    const orderKey = [S.sort, S.newestFirst, S.cutStack, S.selected.join()].join('|');
    if (lastOrderKey && orderKey !== lastOrderKey) animAll('.pmap-cell, .page .mini', [{ opacity: 0.3 }, { opacity: 1 }]);
    else if (lastSheet !== -1 && lastSheet !== S.sheetIdx) animAll('.page-wrap .page, .pmap-grid', [{ opacity: 0.4 }, { opacity: 1 }]);
    if (lastRoute && lastRoute !== S.route && !skipPane) { anim($('#pane'), [{ opacity: 0 }, { opacity: 1 }]); }
    lastOrderKey = orderKey; lastSheet = S.sheetIdx; lastRoute = S.route;
  }

  // ---- actions ----
  let opener = null;
  function openLayer(fn) { opener = document.activeElement && document.activeElement.dataset.k; fn(); render(); const d = $('#overlays .dialog'); anim(d, [{ opacity: 0, transform: 'scale(0.98)' }, { opacity: 1, transform: 'scale(1)' }]); const f = $('#overlays input') || $('#overlays .dialog button'); if (f) f.focus(); }
  function closeLayer(fn) { fn(); render(); if (opener) { const el = $(`[data-k="${CSS.escape(opener)}"]`); if (el) el.focus(); } opener = null; }
  function generate() {
    if (!job.n || S.gen) return;
    S.gen = { n: 0, total: job.n }; log(`Rendering ${job.n} inserts`); renderGen();
    S.gen.timer = setInterval(() => {
      S.gen.n = Math.min(S.gen.total, S.gen.n + 3);
      renderGen();
      if (S.gen.n >= S.gen.total) {
        clearInterval(S.gen.timer);
        const base = `${orderedSets().map((s) => s.code).join('-')}_inserts`;
        const files = [`${base}.pdf`];
        if (S.mode === 'shop' && S.bothGutters) files.push(`${base}_${S.noGutter ? 'gutter' : 'no-gutter'}.pdf`);
        const d = new Date();
        S.lastExport = { files, pages: job.sn, sheet: geom().sh.name, mode: S.mode, date: `${d.toLocaleDateString('en-US', { month: 'short', day: 'numeric', year: 'numeric' })} ${String(d.getHours()).padStart(2, '0')}:${String(d.getMinutes()).padStart(2, '0')}` };
        S.exported = [...S.selected]; S.gen = null;
        files.forEach((f) => log(`Saved ${f}`));
        opener = 'gen'; S.dialog = 'export'; render();
        anim($('#overlays .dialog'), [{ opacity: 0, transform: 'scale(0.98)' }, { opacity: 1, transform: 'scale(1)' }]);
        const b = $('[data-k="ex-open"], [data-k="ex-reveal"]'); if (b) b.focus();
      }
    }, 16);
  }
  function addUrl() {
    const v = ($('#url') || {}).value || S.url;
    S.url = v;
    const m = /limitlesstcg\.com\/cards\/(?:[a-z]{2}\/)?([A-Za-z0-9]+)\/?$/i.exec(v.trim());
    if (!m) { S.urlError = "That link isn't a Limitless TCG set page"; render(); return; }
    const code = m[1].toUpperCase();
    if (!D.byCode[code]) { S.urlError = `No set with the code ${code} in the set list`; render(); return; }
    if (S.selected.includes(code)) { S.urlError = `${D.byCode[code].name} is already in this binder`; render(); return; }
    S.selected.push(code); S.url = ''; S.urlError = ''; render();
    anim($(`[data-row="${code}"]`), [{ opacity: 0 }, { opacity: 1 }]);
    toast(`Added ${D.byCode[code].name}`);
  }

  document.addEventListener('click', (e) => {
    const a = e.target.closest('[data-act]');
    if (S.listOpen && !e.target.closest('.selector')) { S.listOpen = false; render(); }
    if (!a) {
      if (e.target.matches('.layer')) closeLayer(() => { S.picker = null; S.dialog = null; });
      return;
    }
    if (a.getAttribute('aria-disabled') === 'true' || a.disabled) return;
    const [act, arg] = a.dataset.act.split(/:(.*)/s);
    switch (act) {
      case 'generate': generate(); break;
      case 'cancel': clearInterval(S.gen.timer); log(`Cancelled at ${S.gen.n} of ${S.gen.total}`); S.gen = null; render(); toast('Generation cancelled. Nothing was saved.'); $('[data-k="gen"]').focus(); break;
      case 'activity': S.activityOpen = !S.activityOpen; render(); if (S.activityOpen) anim($('.activity'), [{ opacity: 0, transform: 'translateX(24px)' }, { opacity: 1, transform: 'none' }]); else $('[data-k="act-open"]').focus(); break;
      case 'picker': openLayer(() => { S.picker = { filter: '', series: 'all' }; }); break;
      case 'close-picker': closeLayer(() => { S.picker = null; }); break;
      case 'close-dialog': closeLayer(() => { S.dialog = null; }); break;
      case 'series': S.picker.series = arg; renderOverlays(); $(`[data-k="cc-${CSS.escape(arg)}"]`).focus(); break;
      case 'series-all': case 'series-none': {
        const f = S.picker.filter.trim().toLowerCase();
        const codes = D.SETS.filter((s) => s.series === arg && (!f || s.name.toLowerCase().includes(f) || s.code.toLowerCase().includes(f))).map((s) => s.code);
        S.selected = act === 'series-all' ? [...new Set([...S.selected, ...codes])] : S.selected.filter((c) => !codes.includes(c));
        render(); break;
      }
      case 'clear-sel': S.selected = []; render(); break;
      case 'remove': {
        const at = S.selected.indexOf(arg), set = D.byCode[arg];
        const row = $(`[data-row="${arg}"]`);
        const done = () => { S.selected.splice(at, 1); render(); toast(`Removed ${set.name}`, { action: { label: 'Undo', act: `undo:${arg}|${at}` } }); };
        if (row && !reduce.matches) row.animate([{ opacity: 1 }, { opacity: 0 }], { duration: 120, easing: EASE }).onfinish = done; else done();
        break;
      }
      case 'undo': { const [code, at] = arg.split('|'); if (!S.selected.includes(code)) S.selected.splice(Number(at), 0, code); S.snack = null; render(); renderSnack(); break; }
      case 'revert': S.selected = [...S.exported]; render(); toast('Selection reverted to the last export'); break;
      case 'retry-list': S.setList = 'loading'; render(); setTimeout(() => { S.setList = 'loaded'; log(`Set list loaded · ${D.SETS.length} sets`); render(); }, 900); break;
      case 'retry-render': S.preview = 'loading'; render(); setTimeout(() => { S.preview = 'ready'; render(); }, 700); break;
      case 'retry-art': S.activity = S.activity.map((x) => (x.err ? { ...x, err: false, msg: x.msg.replace("Couldn't download", 'Downloaded') } : x)); S.snack = null; render(); renderSnack(); break;
      case 'add-url': addUrl(); break;
      case 'prev': case 'next': S.sheetIdx += act === 'next' ? 1 : -1; render(); break;
      case 'goto': S.sheetIdx = Number(arg); S.pageTab = 'sheet'; render(); $('[data-k="tab-sheet"]').focus(); break;
      case 'tab': S.pageTab = arg; render(); break;
      case 'toggle-list': S.listOpen = !S.listOpen; render(); if (S.listOpen) { const sel = $('#card-list [aria-selected="true"]'); if (sel) { sel.scrollIntoView({ block: 'nearest' }); sel.focus(); } } break;
      case 'pick-card': S.card = Number(arg); S.listOpen = false; render(); $('[data-k="card-picker"]').focus(); break;
      case 'enlarge': openLayer(() => { S.dialog = { enlarge: Number(arg) }; }); break;
      case 'mode': S.mode = arg; render(); $(`[data-k="mode-${arg}"]`).focus(); break;
      case 'change-dir': S.outDir = adapter.pickFolder(); render(); toast('Save folder changed'); break;
      case 'open': adapter.openPdf(S.lastExport.files[0]); break;
      case 'reveal': adapter.reveal(); break;
      case 'dismiss-snack': S.snack = null; renderSnack(); break;
    }
  });

  // switches, selects and the slider write to state through data-bind; set picker checkboxes through data-pick
  document.addEventListener('change', (e) => {
    const t = e.target;
    if (t.dataset.pick) { const c = t.dataset.pick; S.selected = t.checked ? [...S.selected, c] : S.selected.filter((x) => x !== c); render(); return; }
    const b = t.dataset.bind; if (!b) return;
    const val = t.type === 'checkbox' ? t.checked : t.type === 'range' ? Number(t.value) : t.value;
    if (b.startsWith('marks.')) S.marks[b.slice(6)] = val; else S[b] = val;
    if (t.type === 'checkbox') { render({ skipPane: true }); setTimeout(() => render(), 140); } else render();
  });
  let blurTimer;
  document.addEventListener('input', (e) => {
    const t = e.target;
    if (t.id === 'pk-filter') { S.picker.filter = t.value; $('#pk-body').innerHTML = pickerBody(); return; }
    if (t.id === 'url') { S.url = t.value; if (S.urlError) { S.urlError = ''; t.closest('.ctl').classList.remove('invalid'); const h = t.closest('.field').querySelector('.helper'); if (h) { h.className = 'helper'; h.textContent = 'For example limitlesstcg.com/cards/SSP'; } } return; }
    if (t.id === 'blur') {
      S.blur = Number(t.value);
      $('#blur-val').textContent = `${S.blur} px`; t.setAttribute('aria-valuetext', `${S.blur} px`);
      $('.range-fill').style.width = `calc((100% - 20px) * ${S.blur / 30})`;
      clearTimeout(blurTimer); blurTimer = setTimeout(() => render({ skipPane: true }), 150);
    }
  });

  // keyboard: drawer arrows, tabs, segmented, listbox, sheet stepping, Escape, focus trap
  document.addEventListener('keydown', (e) => {
    const t = e.target;
    if (e.key === 'Escape') {
      if (S.listOpen) { S.listOpen = false; render(); $('[data-k="card-picker"]').focus(); return; }
      if (S.picker) return closeLayer(() => { S.picker = null; });
      if (S.dialog) return closeLayer(() => { S.dialog = null; });
      if (S.activityOpen) { S.activityOpen = false; render(); $('[data-k="act-open"]').focus(); return; }
      if (S.menuOpen) { S.menuOpen = false; render(); $('#menu-btn').focus(); return; }
      if (S.snack) { S.snack = null; renderSnack(); return; }
    }
    if (e.key === 'Tab') {
      const box = $('#overlays .dialog') || (S.menuOpen ? $('#drawer') : null);
      if (box) {
        const f = [...box.querySelectorAll('button:not([disabled]), input, select, a[href]')].filter((x) => x.offsetParent !== null);
        if (f.length && !box.contains(t)) { e.preventDefault(); f[0].focus(); return; }
        if (f.length && e.shiftKey && t === f[0]) { e.preventDefault(); f[f.length - 1].focus(); }
        else if (f.length && !e.shiftKey && t === f[f.length - 1]) { e.preventDefault(); f[0].focus(); }
      }
      return;
    }
    if (t.classList.contains('nav-item') && (e.key === 'ArrowDown' || e.key === 'ArrowUp')) {
      e.preventDefault(); const items = [...document.querySelectorAll('.nav-item')]; const i = items.indexOf(t);
      items[(i + (e.key === 'ArrowDown' ? 1 : items.length - 1)) % items.length].focus(); return;
    }
    if (t.getAttribute('role') === 'tab' && (e.key === 'ArrowLeft' || e.key === 'ArrowRight')) {
      e.preventDefault(); S.pageTab = S.pageTab === 'sheet' ? 'all' : 'sheet'; render(); $(`[data-k="tab-${S.pageTab}"]`).focus(); return;
    }
    if (t.getAttribute('role') === 'radio' && ['ArrowLeft', 'ArrowRight', 'ArrowUp', 'ArrowDown'].includes(e.key)) {
      e.preventDefault(); S.mode = S.mode === 'home' ? 'shop' : 'home'; render(); $(`[data-k="mode-${S.mode}"]`).focus(); return;
    }
    if (t.closest('#card-list') && (e.key === 'ArrowDown' || e.key === 'ArrowUp')) {
      e.preventDefault(); const sib = e.key === 'ArrowDown' ? t.nextElementSibling : t.previousElementSibling; if (sib) sib.focus(); return;
    }
    if (t.closest('#card-list') && (e.key === 'Enter' || e.key === ' ')) { e.preventDefault(); t.click(); return; }
    if ((e.key === 'ArrowLeft' || e.key === 'ArrowRight') && t.closest('[data-sheetkeys], .pmap, .sheet-nav') && !/INPUT|SELECT/.test(t.tagName)) {
      const n = S.sheetIdx + (e.key === 'ArrowRight' ? 1 : -1);
      if (job && n >= 0 && n < job.sn) { e.preventDefault(); S.sheetIdx = n; render(); }
    }
    if (t.id === 'url' && e.key === 'Enter') { e.preventDefault(); addUrl(); }
  });
  $('#snack').addEventListener('mouseleave', () => { if (S.snack && !S.snack.err) { clearTimeout(snackTimer); snackTimer = setTimeout(() => { S.snack = null; renderSnack(); }, 3000); } });

  // menu (phone)
  $('#menu-btn').addEventListener('click', () => { S.menuOpen = true; render(); setTimeout(() => $('#menu-close').focus(), 50); });
  $('#menu-close').addEventListener('click', () => { S.menuOpen = false; render(); $('#menu-btn').focus(); });

  // ---- routing: one view in the document at a time ----
  function route() {
    const id = (location.hash.match(/^#\/(\w+)/) || [])[1];
    if (!ROUTES.some((r) => r.id === id)) { history.replaceState(null, '', '#/sets'); S.route = 'sets'; } else S.route = id;
    S.menuOpen = false;
    render();
  }
  window.addEventListener('hashchange', route);
  window.addEventListener('resize', () => { placeNavIndicator(); placeTabIndicator(); });

  buildNav();
  if (demo === 'error') { S.activity.push({ t: '14:21', msg: "Couldn't download art for PRE 042", err: true }); S.snack = { msg: "Couldn't download art for PRE 042.", action: { label: 'Retry', act: 'retry-art' }, err: true }; }
  route();
  renderSnack();
  document.fonts.ready.then(() => { placeNavIndicator(); placeTabIndicator(); });
})();
