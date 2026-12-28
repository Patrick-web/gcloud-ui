// The whole entry, copying, exporting, the menu of a line and the list of keys.
(function () {
  'use strict';
  const P = window.P = window.P || {};
  const { entries, PROJECT } = LOGS;
  const h = (...a) => P.h(...a), icon = (n) => P.icon(n);
  const S = () => window.S;
  P.detailKey = 0;
  // Lists, nothing and "no" may be handed to the page: lists are opened, the rest is left out.
  for (const name of ['append', 'replaceChildren']) {
    const real = Element.prototype[name];
    Element.prototype[name] = function (...kids) { return real.apply(this, kids.flat(9).filter((k) => k != null && k !== false && k !== '')); };
  }

  // ---- copying ---------------------------------------------------------------------------------
  P.toast = (text) => { const box = document.querySelector('.toasts'); if (!box) return; const t = h('div', { class: 'toast', role: 'status' }, text); box.append(t); setTimeout(() => t.remove(), 3200); };
  P.copy = (text, said) => {
    const done = () => P.toast(said || 'Copied');
    P.lastCopied = text;
    if (navigator.clipboard && window.isSecureContext) navigator.clipboard.writeText(text).then(done, done); else { const ta = h('textarea', { style: 'position:fixed;opacity:0' }); ta.value = text; document.body.append(ta); ta.select(); try { document.execCommand('copy'); } catch (e) { /* the toast still says what was meant */ } ta.remove(); done(); }
  };
  const clean = (e) => { const o = {}; for (const k of Object.keys(e)) if (k[0] !== '_') o[k] = e[k]; return o; };
  P.json = (e) => JSON.stringify(clean(e), null, 2);
  P.lineText = (e) => `${new Date(e._t).toISOString()} ${e.severity} ${e._src} ${e._m}`;

  // ---- the fields of an entry, flat ---------------------------------------------------------------
  function flat(obj, prefix, out) {
    for (const k of Object.keys(obj)) {
      if (k[0] === '_') continue;
      const v = obj[k];
      const path = prefix ? prefix + (/^[A-Za-z_][\w]*$/.test(k) ? '.' + k : '."' + k + '"') : k;
      if (v && typeof v === 'object' && !Array.isArray(v)) { const size = Object.keys(v).length; if (size > 40 || (prefix.split('.').length >= 3 && JSON.stringify(v).length > 2000)) out.push([path, v, true]); else flat(v, path, out); } else out.push([path, v, Array.isArray(v)]);
    }
    return out;
  }
  const GROUPS = [['Where it came from', /^(resource\.|logName$)/], ['The request', /^httpRequest\./], ['Who did what', /^protoPayload\./], ['What the program wrote', /^(jsonPayload\.|textPayload$)/], ['Labels', /^labels\./], ['Tracing', /^(trace|spanId|traceSampled)$/], ['Other', /./]];
  function factRow(e, path, v, big) {
    const s = S();
    const name = P.fieldName(path);
    const shown = big ? (Array.isArray(v) ? `${P.count(v.length, 'item')}` : `${P.count(Object.keys(v).length, 'field')}, ${P.nf.format(JSON.stringify(v).length)} characters`) : String(v);
    const long = !big && shown.length > 300;
    const val = h('div', { class: 'v' + (typeof v === 'string' && !/\s/.test(v.slice(0, 40)) || typeof v === 'number' ? ' code' : '') }, big ? [h('span', { class: 'quiet' }, shown + ' '), h('button', { class: 'btn', onclick: () => { s.tab = 'json'; P.jsonFocus = path; refresh(e); } }, 'See it in JSON')] : long ? [P.marked(shown.slice(0, 300)) , '… ', h('button', { class: 'btn', onclick: (ev) => { ev.currentTarget.parentNode.replaceChildren(P.marked(shown)); } }, `Show all ${P.nf.format(shown.length)} characters`)] : path === 'timestamp' || path === 'receiveTimestamp' ? [shown, h('span', { class: 'quiet' }, `  ${P.day(Date.parse(v))} ${P.clock(Date.parse(v), true)} ${P.zone()}`)] : P.marked(shown));
    const filterable = !big && v !== null && shown.length < 400;
    return h('div', { class: 'fact', 'data-path': path },
      h('div', { class: 'k' }, name || path.split('.').pop().replace(/"/g, ''), h('small', {}, path.split('.').flatMap((part, n) => (n ? [h('wbr'), '.' + part] : [part])))),
      val,
      h('div', { class: 'acts' },
        filterable && h('button', { class: 'iconbtn', title: `Only lines where ${path} is this`, onclick: () => only(e, path, v) }, icon('plus'), 'Show only'),
        filterable && h('button', { class: 'iconbtn', title: `Leave out lines where ${path} is this`, onclick: () => P.addCond(P.fieldCond(path, v, true)) }, icon('minus'), 'Hide'),
        !big && h('button', { class: 'iconbtn', title: 'Show this field as a column', onclick: () => { if (!s.columns.includes(path)) s.columns.push(path); P.renderResults(); P.toast(`“${path.split('.').pop()}” is now a column. Remove it with the × in its heading.`); } }, icon('view'), 'Column'),
        h('button', { class: 'iconbtn', title: 'Copy the value', onclick: () => P.copy(typeof v === 'object' ? JSON.stringify(v, null, 2) : String(v), 'Copied the value') }, icon('copy'), 'Copy')));
  }
  function only(e, path, v) {
    if (path === 'severity') return P.replaceCond((p) => p.type === 'cmp' && p.path === 'severity', 'severity=' + v);
    if (P.isSource({ type: 'cmp', path, op: '=' })) return P.replaceCond(P.isSource, P.fieldCond(path, v));
    P.addCond(P.fieldCond(path, v));
  }

  // ---- the message, with a stack made readable -------------------------------------------------------
  function messageBox(e) {
    const lines = e._m.split('\n');
    const ours = /northwind|\/app\/|\/srv\/|main\.|handler|checkout|payments/;
    const frame = /^\s+(at |File "|\/|[\w./*()]+\(|[\w./]+\.go:\d+)/;
    const stack = lines.length > 3 && lines.some((l) => frame.test(l));
    const box = h('div', { class: 'msg' });
    const all = () => box.replaceChildren(lines.map((l, i) => h('div', { class: stack && i && frame.test(l) && !ours.test(l) ? 'frame' : stack && i ? 'ours' : '' }, P.marked(l) , l ? '' : ' ')));
    if (lines.length > 14) { box.replaceChildren(lines.slice(0, 12).map((l, i) => h('div', { class: stack && i && frame.test(l) && !ours.test(l) ? 'frame' : '' }, P.marked(l))), h('button', { class: 'btn', style: 'margin-top:8px', onclick: all }, `Show all ${lines.length} lines`)); } else all();
    return box;
  }

  // ---- JSON with folding -------------------------------------------------------------------------------
  function jsonView(e) {
    const pre = h('pre', { class: 'json', id: 'entry-json' });
    const esc = (s) => JSON.stringify(s);
    function node(v, indent, path, depth) {
      const pad = '  '.repeat(indent);
      if (v === null || typeof v !== 'object') { const text = typeof v === 'string' ? esc(v) : String(v); const long = text.length > 1200; return h('span', { class: 'jv ' + (typeof v === 'string' ? 'js' : 'jn'), title: path ? 'Click to filter by this value' : '', onclick: (ev) => { if (String(getSelection())) return; valueMenu(e, path, v, ev.clientX, ev.clientY); } }, long ? text.slice(0, 1200) + '…' : P.marked(text)); }
      const arr = Array.isArray(v), keys = arr ? v.map((_, i) => i) : Object.keys(v).filter((k) => k[0] !== '_');
      if (!keys.length) return arr ? '[]' : '{}';
      const size = JSON.stringify(v).length;
      const out = h('span', {});
      const open = () => { out.replaceChildren(arr ? '[' : '{', h('button', { class: 'fold', title: 'Fold', onclick: close }, '−'), '\n', keys.map((k, i) => [pad + '  ', arr ? '' : [h('span', { class: 'jk' }, esc(k)), ': '], node(v[k], indent + 1, arr ? path : path ? path + (/^[A-Za-z_]\w*$/.test(k) ? '.' + k : '."' + k + '"') : k, depth + 1), i < keys.length - 1 ? ',' : '', '\n']), pad + (arr ? ']' : '}')); };
      const close = () => { out.replaceChildren(arr ? '[ ' : '{ ', h('button', { class: 'fold', onclick: open, title: 'Unfold' }, `${P.count(keys.length, arr ? 'item' : 'field')}, ${P.nf.format(size)} characters`), arr ? ' ]' : ' }'); };
      (size > 3000 && depth > 0 && P.jsonFocus !== path) ? close() : open();
      if (P.jsonFocus === path && path) setTimeout(() => out.scrollIntoView({ block: 'start' }), 0);
      return out;
    }
    pre.append(node(clean(e), 0, '', 0));
    return [h('div', { class: 'subhead' }, h('span', {}, `${P.nf.format(P.json(e).length)} characters. Click a value to filter by it.`), h('span', { class: 'r' }, h('button', { class: 'btn', id: 'copy-json', onclick: () => P.copy(P.json(e), 'Copied the entry as JSON') }, icon('copy'), 'Copy JSON'))), pre];
  }
  function menu(x, y, items) {
    const old = document.querySelector('.menu'); old && old.remove();
    const m = h('div', { class: 'pop menu', role: 'menu' }, items.filter(Boolean).map((it) => (it === '-' ? h('div', { class: 'sep' }) : h('div', { class: 'item', role: 'menuitem', tabindex: '0', onclick: () => { m.remove(); it[1](); } }, it[0], it[2] ? h('kbd', {}, it[2]) : null))));
    document.querySelector('.app').append(m);
    const r = m.getBoundingClientRect();
    m.style.left = Math.min(x, innerWidth - r.width - 8) + 'px'; m.style.top = Math.min(y, innerHeight - r.height - 8) + 'px';
  }
  function valueMenu(e, path, v, x, y) {
    if (!path) return;
    const short = String(v).length > 28 ? String(v).slice(0, 28) + '…' : String(v);
    menu(x, y, [[`Show only ${path.split('.').pop()} = ${short}`, () => only(e, path, v)], [`Hide lines with this value`, () => P.addCond(P.fieldCond(path, v, true))], ['Show as a column', () => { const s = S(); if (!s.columns.includes(path)) s.columns.push(path); P.renderResults(); }], '-', ['Copy the value', () => P.copy(String(v), 'Copied the value')], ['Copy the field name', () => P.copy(path, 'Copied ' + path)]]);
  }
  P.rowMenu = (e, x, y) => menu(x, y, [
    ['Copy the line', () => P.copy(P.lineText(e), 'Copied the line'), '⌘C'], ['Copy the message', () => P.copy(e._m, 'Copied the message')], ['Copy as JSON', () => P.copy(P.json(e), 'Copied the entry as JSON')], ['Copy a link to this line', () => P.copy(linkTo(e), 'Copied a link to this line')], '-',
    [`Show only ${e._src}`, () => P.replaceCond(P.isSource, P.sourceCond(e))], [`Hide ${e._src}`, () => P.addCond('-' + P.sourceCond(e))], e.trace && ['Show this whole request', () => P.setQuery(`trace="${e.trace}"`)], ['Show what happened around it', () => around(e)]]);
  const linkTo = (e) => `gcloud-ui://logs/${PROJECT}?line=${encodeURIComponent(e.insertId)}&at=${new Date(e._t).toISOString()}`;
  function around(e) { const s = S(); s.sel = e; s.query = ''; s.textMode = false; P.zoom(e._t - 60000, e._t + 60000); P.toast('Every line of one minute before and after. The line stays selected.'); setTimeout(() => P.select(e), 900); }

  // ---- this request, and what was around ------------------------------------------------------------------
  const traceCache = new Map();
  function traceOf(e) {
    if (!e.trace) return [];
    if (traceCache.has(e.trace)) return traceCache.get(e.trace);
    const out = []; let lo = 0, hi = entries.length;
    const t0 = e._t - 120000; while (lo < hi) { const mid = (lo + hi) >> 1; if (entries[mid]._t < t0) lo = mid + 1; else hi = mid; }
    for (let i = lo; i < entries.length && entries[i]._t < e._t + 120000; i++) if (entries[i].trace === e.trace) out.push(entries[i]);
    traceCache.set(e.trace, out); return out;
  }
  function timeline(list, e, base) {
    return list.map((x) => { const d = x._t - base; return h('div', { class: 'tline' + (x === e ? ' cur' : ''), role: 'button', tabindex: '0', title: x._m.slice(0, 300), onclick: () => { if (x !== e) { const s = S(); s.sel = x; s.tab = s.tab; P.detailKey++; P.renderList(); refresh(x, e); } } }, h('span', { class: 'off' }, d === 0 ? '0 ms' : (d > 0 ? '+' : '−') + (Math.abs(d) < 10000 ? Math.abs(d) + ' ms' : (Math.abs(d) / 1000).toFixed(1) + ' s')), P.sevEl(x.severity), h('span', { class: 'src' }, x._src), h('span', { class: 'm' }, x._m.split('\n')[0].slice(0, 300))); });
  }
  function requestView(e) {
    const list = traceOf(e);
    if (!e.trace) return h('div', { class: 'state' }, h('h3', {}, 'This line belongs to no request'), h('p', {}, 'The program that wrote it gave no trace id, so lines can\'t be tied together. "Around it" shows what happened at the same time.'));
    if (list.length < 2) return h('div', { class: 'state' }, h('h3', {}, 'Only this line carries the id of the request'), h('p', {}, 'Programs often write their own lines without the id, so they can\'t be tied to the request. "Around it" shows what the same source wrote at the same time.'), h('div', { class: 'acts' }, h('button', { class: 'btn', onclick: () => { S().tab = 'around'; refresh(e); } }, 'Show around it')));
    const span = list[list.length - 1]._t - list[0]._t;
    const srcs = new Set(list.map((x) => x._src));
    const worst = list.reduce((a, x) => (x._sev > a._sev ? x : a), list[0]);
    return [h('div', { class: 'subhead' }, h('span', {}, `${P.count(list.length, 'line')} from ${P.count(srcs.size, 'source')} in ${span < 1000 ? span + ' ms' : (span / 1000).toFixed(2) + ' s'}`, worst._sev >= 400 ? [' · worst: ', P.sevWord(worst.severity)] : ''), h('span', { class: 'r' }, h('button', { class: 'btn', id: 'request-in-list', title: 'Search for this request in the list', onclick: () => P.setQuery(`trace="${e.trace}"`) }, 'Show in the list'))), timeline(list, e, list[0]._t),
      h('div', { class: 'subhead small quiet' }, 'Found by the trace id, in the two minutes before and after this line.')];
  }
  function aroundView(e) {
    let i = entries.indexOf(e);
    if (i < 0) { let lo = 0, hi = entries.length; while (lo < hi) { const mid = (lo + hi) >> 1; if (entries[mid]._t < e._t) lo = mid + 1; else hi = mid; } i = lo; }
    const same = S().aroundSame !== false;
    const pick = (dir) => { const out = []; for (let j = i + dir; j >= 0 && j < entries.length && out.length < 20; j += dir) if (!same || entries[j]._src === e._src) out.push(entries[j]); return out; };
    const list = [...pick(-1).reverse(), e, ...pick(1)];
    return [h('div', { class: 'subhead' }, h('div', { class: 'seg' }, h('button', { class: same ? 'on' : '', onclick: () => { S().aroundSame = true; refresh(e); } }, 'Only ' + e._src), h('button', { class: same ? '' : 'on', onclick: () => { S().aroundSame = false; refresh(e); } }, 'Every source')), h('span', { class: 'r' }, h('button', { class: 'btn', title: 'Search the list for one minute before and after', onclick: () => around(e) }, 'Show in the list'))), timeline(list, e, e._t),
      h('div', { class: 'subhead small quiet' }, '20 lines before and 20 after, whatever the search says.')];
  }

  // ---- the panel -------------------------------------------------------------------------------------------
  function refresh(e) { P.detailKey++; const s = S(); if (s.layout === 'B') P.renderList(); else P.renderPanel(); }
  P.detail = (e, opts) => {
    const s = S();
    const tr = traceOf(e);
    if (s.tab === 'request' && !e.trace) s.tab = 'fields';
    const tab = (id, label, n) => h('button', { class: s.tab === id ? 'on' : '', role: 'tab', id: 'tab-' + id, 'aria-selected': String(s.tab === id), onclick: () => { s.tab = id; P.jsonFocus = null; refresh(e); } }, label, n ? h('span', { class: 'cnt' }, n) : null);
    const i = () => { for (let k = 0; k < s.read; k++) if (entries[s.matched[k]] === e) return k; return -1; };
    const step = (d) => { const k = i(); const n = k + d; if (k >= 0 && n >= 0 && n < s.read) P.select(entries[s.matched[n]]); };
    let body;
    if (s.tab === 'json') body = jsonView(e);
    else if (s.tab === 'request') body = requestView(e);
    else if (s.tab === 'around') body = aroundView(e);
    else {
      const rows = flat(clean(e), '', []);
      const used = new Set();
      body = [messageBox(e),
        h('div', { class: 'msgacts' }, h('button', { class: 'btn', id: 'copy-message', onclick: () => P.copy(e._m, 'Copied the message') }, icon('copy'), 'Copy message'), h('button', { class: 'btn', id: 'copy-entry', onclick: () => P.copy(P.json(e), 'Copied the entry as JSON') }, icon('copy'), 'Copy JSON'), e.trace && h('button', { class: 'btn', id: 'this-request', onclick: () => { s.tab = 'request'; refresh(e); } }, `This request: ${P.count(tr.length, 'line')}`)),
        GROUPS.map(([title, re]) => { const mine = rows.filter((r) => !used.has(r[0]) && re.test(r[0])); mine.forEach((r) => used.add(r[0])); return mine.length ? [h('div', { class: 'group' }, title), mine.map(([p, v, big]) => factRow(e, p, v, big))] : null; }),
        h('div', { class: 'subhead small quiet' }, 'Point at a field to filter by it, hide it, make it a column or copy it.')];
    }
    return h('div', { class: 'detail', 'aria-label': 'The entry' },
      h('div', { class: 'dh' }, P.sevEl(e.severity), h('span', { class: 'when', title: e.timestamp }, h('span', { class: 'hide-narrow' }, P.day(e._t) + ' '), `${P.clock(e._t, true)} · ${e._src}`),
        h('span', { class: 'r' }, !opts.inline && h('button', { class: 'iconbtn', title: 'The line above (↑)', 'aria-label': 'The line above', onclick: () => step(-1) }, icon('up')), !opts.inline && h('button', { class: 'iconbtn', title: 'The line below (↓)', 'aria-label': 'The line below', onclick: () => step(1) }, icon('down')),
          h('button', { class: 'iconbtn', title: 'Copy a link to this line', 'aria-label': 'Copy a link to this line', onclick: () => P.copy(linkTo(e), 'Copied a link to this line') }, icon('link')),
          h('button', { class: 'iconbtn', id: 'close-entry', title: 'Close (Esc)', 'aria-label': 'Close', onclick: () => { if (opts.inline) P.toggleInline(opts.row); else P.select(null); } }, icon('x')))),
      h('div', { class: 'tabs views', role: 'tablist' }, tab('fields', 'Fields'), tab('json', 'JSON'), e.trace ? tab('request', 'This request', tr.length) : null, tab('around', 'Around it')),
      h('div', { class: 'scroll' }, body));
  };

  // ---- export ----------------------------------------------------------------------------------------------
  function csvCell(v) { const s = v === undefined || v === null ? '' : typeof v === 'object' ? JSON.stringify(v) : String(v); return /[",\n]/.test(s) ? '"' + s.replace(/"/g, '""') + '"' : s; }
  function build(format, n) {
    const s = S(); const list = []; for (let i = 0; i < n; i++) list.push(entries[s.matched[i]]);
    if (format === 'csv') { const cols = ['timestamp', 'severity', 'source', ...s.columns, 'message', 'trace', 'insertId']; return [cols.join(','), ...list.map((e) => [e.timestamp, e.severity, e._src, ...s.columns.map((c) => LQL.read(e, c)), e._m, e.trace, e.insertId].map(csvCell).join(','))].join('\n') + '\n'; }
    if (format === 'jsonl') return list.map((e) => JSON.stringify(clean(e))).join('\n') + '\n';
    return JSON.stringify(list.map(clean), null, 2) + '\n';
  }
  P.exportDialog = () => {
    const s = S();
    if (!s.read) { P.toast(s.fail ? 'There are no lines to export, because none could be read.' : 'There are no lines to export.'); return; }
    let format = 'csv';
    const whole = P.complete();
    const name = () => `logs-${PROJECT}-${P.day(s.to).replace(' ', '-')}-${P.clock(s.to).slice(0, 5).replace(':', '')}.${format === 'jsonl' ? 'jsonl' : format}`;
    const fileLine = h('span', { class: 'mono' });
    const opt = (v, label, note) => h('label', { class: 'opt' }, h('input', { type: 'radio', name: 'format', value: v, checked: v === format, onchange: () => { format = v; fileLine.textContent = name(); } }), h('span', {}, label, h('div', { class: 'small quiet' }, note)));
    const save = (copyIt) => {
      const text = build(format, s.read);
      if (copyIt) P.copy(text, `Copied ${P.count(s.read, 'line')}`); else { const a = h('a', { href: URL.createObjectURL(new Blob([text], { type: 'text/plain' })), download: name() }); document.body.append(a); a.click(); a.remove(); P.toast(`Saved ${P.count(s.read, 'line')} to ${name()}` + (whole ? '' : '. The file is not complete: it says so in its name in the app.')); }
      veil.remove();
    };
    const veil = h('div', { class: 'veil', onmousedown: (ev) => { if (ev.target === veil) veil.remove(); } }, h('div', { class: 'dialog', role: 'dialog', 'aria-label': 'Export' },
      h('h3', {}, `Export ${P.count(s.read, 'line')}`),
      h('div', { class: 'in' },
        h('div', { class: 'facts2' }, h('span', {}, 'Search'), h('span', { class: 'mono' }, s.query ? s.query.replace(/\n/g, '  ') : 'Every line'), h('span', {}, 'Time'), h('span', {}, `${P.day(s.from)} ${P.clock(s.from)} to ${P.day(s.to)} ${P.clock(s.to)} ${P.zone()}`), h('span', {}, 'File'), fileLine),
        !whole && h('div', { class: 'warnbox', role: 'alert' }, icon('warning'), h('div', {}, h('b', {}, 'This is not everything. '), s.fail ? `Reading stopped, so the file holds the ${P.count(s.read, 'line')} read so far, back to ${P.clock(P.coverage())}.` : `Only the ${P.count(s.read, 'line')} read so far are exported, back to ${P.clock(P.coverage())}. `, !s.fail && h('button', { class: 'btn', style: 'margin-top:6px', onclick: () => { veil.remove(); P.toast('In the app: reads the rest first, with a count and a Stop button, then saves.'); } }, 'Read all of it first'))),
        opt('csv', 'CSV', 'For a spreadsheet. One row a line, with the columns on screen.'), opt('jsonl', 'JSON Lines', 'One whole entry on each line. For jq and scripts.'), opt('json', 'JSON', 'One list with every whole entry, as Google gives them.')),
      h('div', { class: 'btns' }, h('button', { class: 'btn', onclick: () => veil.remove() }, 'Cancel'), h('button', { class: 'btn', id: 'export-copy', onclick: () => save(true) }, 'Copy'), h('button', { class: 'btn primary', id: 'export-save', onclick: () => save(false) }, 'Save the file'))));
    document.querySelector('.app').append(veil);
    fileLine.textContent = name();
    veil.querySelector('#export-save').focus();
  };
  P.keysDialog = () => {
    const keys = [['Search', '/'], ['Line below, line above', '↓ ↑  or  J K'], ['Open or close the entry', 'Enter, Esc'], ['Copy the line', '⌘C'], ['Only errors, and back', 'E'], ['Live, and back', 'L'], ['Read again', '⌘R'], ['Export', '⌘E'], ['Run the query text', '⌘Enter'], ['This list', '?']];
    const veil = h('div', { class: 'veil', onmousedown: (ev) => { if (ev.target === veil) veil.remove(); } }, h('div', { class: 'dialog', role: 'dialog', 'aria-label': 'Keyboard shortcuts' }, h('h3', {}, 'Keyboard shortcuts'), h('div', { class: 'in' }, h('div', { class: 'keys' }, keys.map(([a, b]) => [h('span', {}, a), h('kbd', {}, b)]))), h('div', { class: 'btns' }, h('button', { class: 'btn', onclick: () => veil.remove() }, 'Close'))));
    document.querySelector('.app').append(veil); veil.querySelector('button').focus();
  };
})();
