const f = (size, when) => ({ size, when });
const TREE = {
  '2026': {
    '12': {
      'reconciliation-exports-for-the-finance-team': {
        'payment-provider-settlements-by-merchant-and-currency': {
          'settlement-report-northwind-marketplace-EUR-2026-12-28-final.csv': f('2.4 MB','28 Dec, 23:10'),
          'settlement-report-northwind-marketplace-EUR-2026-12-28-final-corrected.csv': f('2.4 MB','29 Dec, 08:02'),
          'settlement-report-northwind-marketplace-USD-2026-12-28-final.csv': f('1.1 MB','28 Dec, 23:11'),
        },
        'summary.csv': f('18 KB','29 Dec, 08:05'),
      },
      'invoice-run-final.pdf': f('840 KB','27 Dec, 17:42'),
      'invoice-run-draft.pdf': f('812 KB','26 Dec, 11:15'),
      'totals.json': f('3 KB','27 Dec, 17:43'),
    },
    '11': { 'invoice-run-final.pdf': f('790 KB','28 Nov, 16:20') },
  },
  '2025': { 'archive.zip': f('1.2 GB','2 Jan 2026, 09:00') },
  'templates': { 'invoice.html': f('12 KB','4 Oct, 10:12'), 'logo.svg': f('2 KB','4 Oct, 10:12') },
  'README.txt': f('1 KB','1 Sep, 09:00'),
};
const { app, main } = shell({ page:'columns', tool:'box', path:'northwind-prod-4481 / Buckets / northwind-invoices' });
let mode = 'columns', path = ['2026','12'], sel = new Set(), preview = true, widths = {}, sort = 'name';
const isFile = n => n && 'size' in n;
const node = p => p.reduce((n, k) => n[k], TREE);
const entries = p => Object.entries(node(p)).sort(([a,x],[b,y]) => isFile(x) - isFile(y) || a.localeCompare(b));
const middle = (name, px) => { const max = Math.max(10, Math.floor((px - 60) / 7.1)); if (name.length <= max) return name; const tail = Math.ceil(max * .55); return name.slice(0, max - tail - 1) + '…' + name.slice(-tail); };
// Two files must never shorten to the same text: then the cut keeps the part that differs.
function label(name, siblings, px) {
  const cut = middle(name, px), twins = siblings.filter(s => s !== name && middle(s, px) === cut);
  if (!twins.length) return cut;
  const d = Math.min(...twins.map(t => [...name].findIndex((c, i) => c !== t[i]))), max = Math.floor((px - 60) / 7.1);
  return name.slice(0, 5) + '…' + name.slice(d, d + max - 7) + (name.length > d + max - 7 ? '…' : '');
}
const glyph = n => icon(isFile(n) ? 'file' : 'folder');
function draw() {
  const file = path.length && isFile(node(path)) ? node(path) : null;
  const dirs = file ? path.slice(0,-1) : path;
  const levels = Array.from({ length: dirs.length + 1 }, (_, i) => dirs.slice(0, i));
  const name = path[path.length - 1];
  main.innerHTML = `<div class="toolbar"><span class="crumbs">${['northwind-invoices', ...dirs].map((c,i) => `<button class="btn plain" data-crumb="${i}">${esc(middle(c, 190))}</button>`).join(icon('chev'))}</span><span class="grow"></span>
      <span class="seg"><button data-mode="columns" class="${mode==='columns'?'on':''}">Columns</button><button data-mode="list" class="${mode==='list'?'on':''}">List</button></span>
      <button class="btn">Download</button><button class="btn primary">Upload</button></div>
    <div class="split">${mode === 'columns' ? `<div class="cols">${levels.map((p,i) => { const w = widths[i] || 240; return `<div class="col" style="width:${w}px">${entries(p).map(([k,n]) => { const on = path[i] === k, many = i === dirs.length && sel.has(k);
        return `<div class="item ${many || (on && i === path.length-1) ? 'on' : on ? 'trail' : ''}" data-level="${i}" data-name="${esc(k)}" title="${esc(k)}">${glyph(n)}<span>${esc(label(k, entries(p).map(x => x[0]), w))}</span>${isFile(n) ? '' : icon('chev')}</div>`; }).join('')}</div><div class="grip" data-grip="${i}"></div>`; }).join('')}</div>`
      : `<div class="body"><table><thead><tr><th style="width:56%" data-sort="name">Name</th><th class="num" style="width:110px">Size</th><th data-sort="when">Changed</th></tr></thead><tbody>${entries(dirs).sort((a,b) => sort==='when' ? (b[1].when||'').localeCompare(a[1].when||'', undefined, {numeric:true}) : 0).map(([k,n]) => `<tr class="${k===name?'on':''}" data-level="${dirs.length}" data-name="${esc(k)}" title="${esc(k)}"><td>${glyph(n)} ${esc(middle(k, 520))}</td><td class="num">${n.size||''}</td><td>${n.when||''}</td></tr>`).join('')}</tbody></table></div>`}
    ${file && preview ? `<aside class="side" style="width:340px"><div class="side-head"><span class="grow fname">${esc(name)}</span><button class="btn plain" id="shut" aria-label="Close preview">${icon('x')}</button></div>
      <div class="side-body"><div class="shot">${name.endsWith('.csv') ? 'merchant,currency,gross,fees<br>m_1042,EUR,4200.00,63.00<br>m_0881,EUR,1850.00,27.75<br>m_2210,EUR,930.00,13.95' : name.endsWith('.json') ? '{<br>&nbsp;"invoices": 1204,<br>&nbsp;"total": "88,412.50"<br>}' : icon('file')}</div>
      <div class="fact"><span class="quiet">Size</span><span>${file.size}</span></div><div class="fact"><span class="quiet">Changed</span><span>${file.when}</span></div><div class="fact"><span class="quiet">Path</span><span>gs://northwind-invoices/${esc(path.join('/'))}</span></div></div></aside>` : ''}</div>
    <div class="status"><span>${sel.size > 1 ? `${sel.size} selected` : `${entries(dirs).length} items`}</span><span>${mode==='columns' ? 'Arrows move, Space previews, Cmd or Shift selects' : 'Click Name or Changed to sort'}</span></div>`;
  const c = $('.cols'); if (c) c.scrollLeft = c.scrollWidth;
}
function choose(level, name, e = {}) {
  const dirs = isFile(node(path)) ? path.slice(0,-1) : path, parent = dirs.slice(0, level);
  if ((e.metaKey || e.shiftKey) && level === dirs.length) {
    const names = entries(parent).map(x => x[0]);
    if (!sel.size && path.length > level) sel.add(path[level]);
    if (e.shiftKey) { const a = names.indexOf(path[level] ?? name), b = names.indexOf(name); names.slice(Math.min(a,b), Math.max(a,b)+1).forEach(n => sel.add(n)); }
    else sel.has(name) ? sel.delete(name) : sel.add(name);
  } else { sel.clear(); path = [...parent, name]; preview = true; }
  draw();
}
main.addEventListener('click', e => {
  const item = e.target.closest('[data-name]'); if (item) return choose(+item.dataset.level, item.dataset.name, e);
  if (e.target.closest('[data-sort]')) { sort = e.target.closest('[data-sort]').dataset.sort; return draw(); }
  const t = e.target.closest('button'); if (!t) return;
  if (t.dataset.mode) mode = t.dataset.mode;
  if (t.dataset.crumb) { path = path.slice(0, +t.dataset.crumb); sel.clear(); }
  if (t.id === 'shut') preview = false;
  draw();
});
main.addEventListener('pointerdown', e => {
  const g = e.target.closest('[data-grip]'); if (!g) return;
  const i = +g.dataset.grip, start = e.clientX, w = widths[i] || 240; e.preventDefault();
  const move = m => { widths[i] = Math.max(160, Math.min(560, w + m.clientX - start)); const left = $('.cols').scrollLeft; draw(); $('.cols').scrollLeft = left; };
  const up = () => { removeEventListener('pointermove', move); removeEventListener('pointerup', up); };
  addEventListener('pointermove', move); addEventListener('pointerup', up);
});
document.addEventListener('keydown', e => {
  if (!['ArrowUp','ArrowDown','ArrowLeft','ArrowRight',' ','Escape'].includes(e.key)) return;
  e.preventDefault();
  if (e.key === ' ') { preview = !preview; return draw(); }
  if (e.key === 'Escape') { if (sel.size) sel.clear(); else preview = false; return draw(); }
  if (!path.length) return choose(0, entries([])[0][0]);
  const level = path.length - 1, names = entries(path.slice(0, level)).map(x => x[0]), at = names.indexOf(path[level]);
  sel.clear();
  if (e.key === 'ArrowLeft' && level) path = path.slice(0, -1);
  if (e.key === 'ArrowRight' && !isFile(node(path))) path = [...path, entries(path)[0][0]];
  if (e.key === 'ArrowDown' || e.key === 'ArrowUp') path[level] = names[Math.max(0, Math.min(names.length-1, at + (e.key === 'ArrowDown' ? 1 : -1)))];
  preview = true; draw();
});
document.head.insertAdjacentHTML('beforeend', `<style>
.crumbs { display:flex; align-items:center; gap:2px; min-width:0; overflow:hidden; color:var(--quiet); } .crumbs .btn:last-child { color:var(--text); font-weight:500; }
.cols { flex:1; min-width:0; display:flex; overflow-x:auto; }
.col { flex:none; overflow-y:auto; padding:var(--xs); }
.grip { flex:none; width:5px; margin:0 -2px; cursor:col-resize; background:linear-gradient(90deg,transparent 2px,var(--line) 2px,var(--line) 3px,transparent 3px); }
.item { display:flex; align-items:center; gap:var(--sm); height:var(--h-side-row); padding:0 var(--sm); border-radius:6px; white-space:nowrap; user-select:none; }
.item span { flex:1; overflow:hidden; text-overflow:ellipsis; } .item svg { color:var(--quiet); }
.item:hover { background:var(--hover); } .item.on { background:var(--selected); outline:1px solid var(--focus); outline-offset:-1px; } .item.trail { background:var(--selected); }
th[data-sort] { cursor:pointer; }
.fname { overflow-wrap:anywhere; font-weight:500; }
.shot { height:170px; border:1px solid var(--line); border-radius:var(--radius); background:var(--card); padding:var(--md); font:12px/18px var(--mono); overflow:hidden; margin-bottom:var(--md); } .shot svg { width:40px; height:40px; display:block; margin:52px auto; color:var(--quiet); }
.fact { display:flex; justify-content:space-between; gap:var(--lg); padding:var(--sm) 0; border-bottom:1px solid var(--line); } .fact span:last-child { text-align:right; overflow-wrap:anywhere; min-width:0; }
</style>`);
const s = new URLSearchParams(location.search);
if (s.get('deep')) path = ['2026','12','reconciliation-exports-for-the-finance-team','payment-provider-settlements-by-merchant-and-currency','settlement-report-northwind-marketplace-EUR-2026-12-28-final.csv'];
if (s.get('mode')) mode = s.get('mode');
draw();
