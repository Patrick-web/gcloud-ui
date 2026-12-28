// The prototype of the Logging tool. One state, three layouts over the same data.
(function () {
  'use strict';
  const { entries, PROJECT, RANK } = LOGS;
  const PAGE = 1000, FIRST_READ = 5000;
  const $ = (sel, root) => (root || document).querySelector(sel);

  // ---- small helpers ----------------------------------------------------------------------
  function h(tag, attrs, ...kids) {
    const el = document.createElement(tag);
    for (const k in attrs || {}) {
      const v = attrs[k];
      if (v == null || v === false) continue;
      if (k === 'class') el.className = v; else if (k.startsWith('on')) el.addEventListener(k.slice(2), v); else if (k === 'html') el.innerHTML = v; else el.setAttribute(k, v === true ? '' : v);
    }
    for (const kid of kids.flat(9)) if (kid != null && kid !== false) el.append(kid.nodeType ? kid : document.createTextNode(kid));
    return el;
  }
  const ICONS = {
    search: '<circle cx="7" cy="7" r="4.5"/><path d="m10.5 10.5 3 3"/>', x: '<path d="m4 4 8 8M12 4l-8 8"/>', down: '<path d="m4 6 4 4 4-4"/>', up: '<path d="m4 10 4-4 4 4"/>', right: '<path d="m6 4 4 4-4 4"/>',
    clock: '<circle cx="8" cy="8" r="5.5"/><path d="M8 5v3l2 1.5"/>', export: '<path d="M8 2.5v7m0 0L5.5 7M8 9.5 10.5 7M3 11v2h10v-2"/>', link: '<path d="M6.5 9.5a2.5 2.5 0 0 0 3.5 0l2-2a2.5 2.5 0 0 0-3.5-3.5l-.5.5M9.500 6.500a2.500 2.500 0 0 0-3.500 0l-2 2a2.500 2.500 0 0 0 3.500 3.500l.5-.5"/>',
    star: '<path d="m8 2.5 1.7 3.5 3.8.5-2.8 2.700.700 3.800L8 11.200 4.600 13l.7-3.800L2.500 6.500l3.800-.5z"/>', copy: '<rect x="5.500" y="5.500" width="7.500" height="7.500" rx="1.500"/><path d="M3 10.500V4a1 1 0 0 1 1-1h6.500"/>',
    code: '<path d="m5.500 5-3 3 3 3M10.500 5l3 3-3 3"/>', view: '<rect x="2.500" y="3" width="11" height="10" rx="1.500"/><path d="M6.500 3v10M10 3v10"/>', refresh: '<path d="M13 8a5 5 0 1 1-1.500-3.500M13 3v2.500h-2.500"/>',
    error: '<circle cx="8" cy="8" r="5.500"/><path d="M8 5v3.500M8 10.800v.1"/>', warning: '<path d="M8 2.500 14 13H2z"/><path d="M8 6.500v3M8 11.300v.1"/>', info: '<circle cx="8" cy="8" r="5.500"/><path d="M8 7.500V11M8 5.200v.1"/>', debug: '<circle cx="8" cy="8" r="2"/>', notice: '<circle cx="8" cy="8" r="5.500"/><path d="m5.500 8 2 2 3-4"/>', critical: '<path d="M5.200 2.500h5.600l2.700 2.700v5.600l-2.700 2.700H5.200l-2.700-2.700V5.200z"/><path d="M8 5v3.500M8 10.800v.1"/>',
    plus: '<path d="M8 3.500v9M3.500 8h9"/>', minus: '<path d="M3.500 8h9"/>', keyboard: '<rect x="1.500" y="4" width="13" height="8" rx="1.500"/><path d="M4 6.500h.1M6.500 6.500h.1M9 6.500h.1M11.500 6.500h.1M5 9.500h6"/>', logs: '<path d="M3 4h10M3 8h10M3 12h6"/>', db: '<ellipse cx="8" cy="4" rx="5" ry="2"/><path d="M3 4v8c0 1.100 2.200 2 5 2s5-.9 5-2V4M3 8c0 1.100 2.200 2 5 2s5-.9 5-2"/>', box: '<path d="M2.500 5h11v8h-11zM2 3h12v2H2zM6.500 8h3"/>', shield: '<path d="M8 2 3 4v4c0 3 2.200 5 5 6 2.800-1 5-3 5-6V4z"/>', gear: '<circle cx="8" cy="8" r="2"/><path d="M8 1.500v2M8 12.500v2M1.500 8h2M12.500 8h2M3.400 3.400l1.400 1.400M11.200 11.200l1.400 1.400M3.400 12.600l1.400-1.400M11.200 4.800l1.400-1.400"/>', lock: '<rect x="3.500" y="7" width="9" height="6.500" rx="1.500"/><path d="M5.500 7V5a2.500 2.500 0 0 1 5 0v2"/>', folder: '<path d="M2 4.500h4l1.500 1.500H14v7H2z"/>', updown: '<path d="m5 6 3-3 3 3M5 10l3 3 3-3"/>',
  };
  const icon = (name) => { const s = document.createElementNS('http://www.w3.org/2000/svg', 'svg'); s.setAttribute('viewBox', '0 0 16 16'); s.setAttribute('class', 'i'); s.setAttribute('aria-hidden', 'true'); s.innerHTML = ICONS[name] || ''; return s; };
  const nf = new Intl.NumberFormat('en-GB');
  const count = (n, one, many) => `${nf.format(n)} ${n === 1 ? one : many || one + 's'}`;
  const pad = (n, w = 2) => String(n).padStart(w, '0');
  const MONTHS = ['Jan', 'Feb', 'Mar', 'Apr', 'May', 'Jun', 'Jul', 'Aug', 'Sep', 'Oct', 'Nov', 'Dec'];
  function parts(t) { const d = new Date(t); return S.utc ? { D: d.getUTCDate(), M: d.getUTCMonth(), h: d.getUTCHours(), m: d.getUTCMinutes(), s: d.getUTCSeconds(), ms: d.getUTCMilliseconds() } : { D: d.getDate(), M: d.getMonth(), h: d.getHours(), m: d.getMinutes(), s: d.getSeconds(), ms: d.getMilliseconds() }; }
  const clock = (t, ms) => { const p = parts(t); return `${pad(p.h)}:${pad(p.m)}:${pad(p.s)}` + (ms ? '.' + pad(p.ms, 3) : ''); };
  const hm = (t) => { const p = parts(t); return `${pad(p.h)}:${pad(p.m)}`; };
  const day = (t) => { const p = parts(t); return `${p.D} ${MONTHS[p.M]}`; };
  const zone = () => (S.utc ? 'UTC' : (new Intl.DateTimeFormat('en-GB', { timeZoneName: 'short' }).formatToParts(new Date()).find((x) => x.type === 'timeZoneName') || {}).value || 'local time');
  function ago(ms) { const s = Math.round(ms / 1000); if (s < 5) return 'just now'; if (s < 90) return `${s} seconds ago`; const m = Math.round(s / 60); if (m < 90) return `${m} minutes ago`; const hh = Math.round(m / 60); return hh < 36 ? `${hh} hours ago` : `${Math.round(hh / 24)} days ago`; }
  const sevWord = (s) => s[0] + s.slice(1).toLowerCase();
  const sevIcon = (s) => (RANK[s] >= 600 ? 'critical' : RANK[s] >= 500 ? 'error' : RANK[s] >= 400 ? 'warning' : RANK[s] >= 300 ? 'notice' : RANK[s] >= 200 ? 'info' : 'debug');
  const sevEl = (s) => h('span', { class: 'sev s-' + s.toLowerCase() }, icon(sevIcon(s)), h('span', {}, sevWord(s)));
  const logId = (e) => decodeURIComponent(e.logName.slice(e.logName.indexOf('/logs/') + 6));

  // ---- what the fields are called -----------------------------------------------------------
  const FIELDS = [
    { path: 'severity', name: 'Severity' }, { path: 'resource.labels.service_name', name: 'Service' }, { path: 'resource.labels.job_name', name: 'Job' }, { path: 'resource.labels.container_name', name: 'Container' },
    { path: 'resource.labels.url_map_name', name: 'Load balancer' }, { path: 'resource.labels.instance_id', name: 'Instance' }, { path: 'resource.labels.bucket_name', name: 'Bucket' }, { path: 'resource.labels.email_id', name: 'Service account' },
    { path: 'resource.labels.revision_name', name: 'Revision' }, { path: 'resource.type', name: 'Resource type' }, { path: 'logName', name: 'Log' },
    { path: 'httpRequest.status', name: 'Status' }, { path: 'httpRequest.requestMethod', name: 'Method' }, { path: 'httpRequest.latency', name: 'Took' }, { path: 'httpRequest.requestUrl', name: 'Address' }, { path: 'httpRequest.remoteIp', name: 'From' }, { path: 'httpRequest.userAgent', name: 'Browser' },
    { path: 'trace', name: 'Request' }, { path: 'textPayload', name: 'Text' }, { path: 'jsonPayload.message', name: 'Message' }, { path: 'protoPayload.methodName', name: 'Action' }, { path: 'protoPayload.authenticationInfo.principalEmail', name: 'Who' }, { path: 'protoPayload.resourceName', name: 'On' }, { path: 'timestamp', name: 'Time' },
  ];
  const fieldName = (path) => (FIELDS.find((f) => f.path === path) || {}).name;
  const SOURCE_KEY = { cloud_run_revision: 'service_name', cloud_run_job: 'job_name', k8s_container: 'container_name', http_load_balancer: 'url_map_name', spanner_instance: 'instance_id', gcs_bucket: 'bucket_name', service_account: 'email_id' };
  const SOURCE_PATH = /^resource\.labels\.(service_name|job_name|container_name|url_map_name|instance_id|bucket_name|email_id)$/;
  const sourceCond = (e) => `resource.labels.${SOURCE_KEY[e.resource.type] || 'project_id'}="${e._src}"`;
  const OPWORD = { '=': '', ':': 'has', '!=': 'is not', '>=': 'at least', '>': 'over', '<=': 'at most', '<': 'under', '=~': 'matches', '!~': 'does not match' };
  const SEV_PHRASE = { ERROR: 'Errors and worse', WARNING: 'Warnings and worse', INFO: 'Info and worse', NOTICE: 'Notices and worse', CRITICAL: 'Critical and worse' };
  function chipLabel(tree) {
    if (tree.type === 'not') return chipLabel(tree.part);
    if (tree.type === 'text') return `“${tree.value}”`;
    if (tree.type === 'cmp' && !tree.fn && tree.value.value !== undefined) {
      const v = tree.value.value;
      if (tree.path === 'severity' && tree.op === '>=' && SEV_PHRASE[v.toUpperCase()]) return SEV_PHRASE[v.toUpperCase()];
      if (tree.path === 'trace' && tree.op === '=') return 'One request ' + v.slice(-8);
      const name = fieldName(tree.path);
      if (name) return [h('span', { class: 'k' }, name + (OPWORD[tree.op] ? ' ' + OPWORD[tree.op] : '')), ' ', tree.path === 'severity' ? sevWord(v) : tree.path === 'logName' ? decodeURIComponent(v.slice(v.indexOf('/logs/') + 6)) : v];
    }
    return LQL.text(tree);
  }

  // ---- state -------------------------------------------------------------------------------
  const S = window.S = {
    layout: 'C', theme: 'dark', width: 'full', sim: 'normal',
    query: '', textMode: false, error: null, tree: { type: 'all' }, pred: () => true,
    range: { kind: 'last', minutes: 60 }, now: LOGS.NOW, utc: false,
    matched: [], read: 0, target: FIRST_READ, reading: false, fail: null, fromKnown: false, slowSince: 0, known: new Set(), readAt: Date.now(), from: 0, to: 0,
    sel: null, tab: 'fields', columns: [], wrap: false, compact: false, expanded: [], live: false, fresh: 0, pendingNew: 0,
    saved: [{ name: 'Checkout errors', q: 'resource.labels.service_name="checkout-api"\nseverity>=ERROR' }],
    recent: [], run: 0, timer: 0, openPop: null,
  };
  const SUGGESTED = [
    { name: 'Errors and worse', q: 'severity>=ERROR' }, { name: 'Requests that failed (status 500 and up)', q: 'httpRequest.status>=500' }, { name: 'Slow requests (over 1 second)', q: 'httpRequest.latency>1s' },
    { name: 'Who changed something (audit log)', q: 'log_id("cloudaudit.googleapis.com/activity")' },
  ];
  const RANGES = [5, 15, 60, 360, 1440, 10080];
  const rangeWord = (m) => (m < 60 ? `${m} minutes` : m === 60 ? 'hour' : m < 1440 ? `${m / 60} hours` : m === 1440 ? 'day' : `${m / 1440} days`);
  function rangeLabel() {
    const r = S.range;
    if (S.live) return 'Live';
    if (r.kind === 'last') return 'Last ' + rangeWord(r.minutes);
    const same = day(r.from) === day(r.to);
    return `${same ? '' : day(r.from) + ' '}${clock(r.from)} to ${same ? '' : day(r.to) + ' '}${clock(r.to)}`;
  }
  const inWords = () => (S.range.kind === 'last' ? 'the last ' + rangeWord(S.range.minutes) : rangeLabel());
  const bounds = () => (S.range.kind === 'last' ? [S.now - S.range.minutes * 60000, S.now] : [S.range.from, S.range.to]);
  function lowerBound(t) { let lo = 0, hi = entries.length; while (lo < hi) { const mid = (lo + hi) >> 1; if (entries[mid]._t < t) lo = mid + 1; else hi = mid; } return lo; }

  // ---- asking for lines -----------------------------------------------------------------------
  const FAILS = {
    denied: { title: `You may not read logs in ${PROJECT}`, todo: 'Ask an owner of the project for the role Logs Viewer. It holds the permission logging.logEntries.list.', button: 'Try again', raw: `403 PERMISSION_DENIED\nPermission 'logging.logEntries.list' denied on resource 'projects/${PROJECT}' (or it may not exist).` },
    rate: { title: 'Google allows 60 reads a minute, and they are used up', todo: 'Reading goes on by itself.', button: 'Go on now', raw: `429 RESOURCE_EXHAUSTED\nQuota exceeded for quota metric 'Read requests' and limit 'Read requests per minute' of service 'logging.googleapis.com' for consumer 'project_number:448100001234'.` },
    offline: { title: 'This Mac is not connected', todo: 'Check the network, then try again.', button: 'Try again', raw: 'dns error: failed to lookup address information for logging.googleapis.com' },
    google: { title: 'Google stopped answering', todo: 'This is usually over in a minute.', button: 'Try again', raw: '503 UNAVAILABLE\nThe service is currently unavailable.' },
    login: { title: 'Your login has expired', todo: 'Log in again to go on reading.', button: 'Log in again', raw: '401 UNAUTHENTICATED\nRequest had invalid authentication credentials. Expected OAuth 2 access token.' },
  };
  function setQuery(q, opts) {
    S.query = q.trim();
    $('.bar input') && ($('.bar input').value = '');
    run(opts);
  }
  function run(opts) {
    opts = opts || {};
    let tree;
    try { tree = LQL.parse(S.query); S.pred = LQL.compile(tree); S.pred(entries[0]); } catch (err) {
      S.error = { message: err.message, at: err.at || 0 };
      S.textMode = true; renderBar(); return;
    }
    S.tree = tree; S.error = null;
    if (LQL.chips(tree) === null) S.textMode = true;
    if (S.query && !opts.quiet) { S.recent = [S.query, ...S.recent.filter((q) => q !== S.query)].slice(0, 5); }
    const [from, to] = bounds();
    S.from = from; S.to = to;
    const lo = lowerBound(from), hi = lowerBound(to + 1);
    const all = [];
    for (let i = hi - 1; i >= lo; i--) if (S.pred(entries[i])) all.push(i);
    clearTimeout(S.timer);
    const id = ++S.run;
    S.expanded = []; S.pendingNew = 0; S.target = FIRST_READ; S.fromKnown = false; S.slowSince = 0;
    if (!opts.keep) { S.sel = S.sel && S.pred(S.sel) && S.sel._t >= from && S.sel._t <= to ? S.sel : null; }
    const failing = S.sim !== 'normal' && S.sim !== 'slow';
    if (failing && (S.sim === 'denied' || S.sim === 'offline' || S.sim === 'login')) {
      // Google can't be asked. What was read before and still matches stays.
      S.matched = all.filter((i) => S.known.has(i)); S.read = S.matched.length; S.reading = false; S.fail = S.sim; S.fromKnown = true;
      renderAll(); return;
    }
    S.matched = all; S.read = 0; S.reading = true; S.fail = null;
    renderAll();
    $('.list').scrollTop = 0;
    if (S.sim === 'slow') { S.slowSince = Date.now(); const tick = () => { if (S.run !== id) return; if (Date.now() - S.slowSince > 6000) { S.slowSince = 0; page(id); } else { renderFoot(); renderList(); S.timer = setTimeout(tick, 500); } }; S.timer = setTimeout(tick, 500); } else S.timer = setTimeout(() => page(id), 160);
  }
  function page(id) {
    if (S.run !== id) return;
    // The pretended faults stop the reading part of the way, also when only a few lines match.
    const limit = S.sim === 'google' ? Math.min(2 * PAGE, Math.ceil(S.matched.length / 2)) : S.sim === 'rate' && !S.rateDone ? Math.min(PAGE, Math.ceil(S.matched.length / 2)) : Infinity;
    if (S.read >= limit && S.read < S.matched.length) {
      S.reading = false; S.fail = S.sim;
      if (S.sim === 'rate') { S.rateLeft = 20; const tick = () => { if (S.run !== id || S.fail !== 'rate') return; S.rateLeft--; if (S.rateLeft <= 0) { resume(); } else { renderNotice(); S.timer = setTimeout(tick, 1000); } }; S.timer = setTimeout(tick, 1000); }
      renderAll(); return;
    }
    const upto = Math.min(S.matched.length, S.read + PAGE, limit);
    for (let i = S.read; i < upto; i++) S.known.add(S.matched[i]);
    S.read = upto; S.readAt = Date.now();
    if (S.read >= S.matched.length || S.read >= S.target) S.reading = false;
    renderResults();
    if (S.reading) S.timer = setTimeout(() => page(id), 140);
  }
  function resume() { S.fail = null; S.rateDone = true; S.reading = true; renderAll(); const id = S.run; S.timer = setTimeout(() => page(id), 200); setTimeout(() => { S.rateDone = false; }, 4000); }
  function readOlder() { if (S.reading || S.fail || S.read >= S.matched.length) return; S.target = S.read + FIRST_READ; S.reading = true; renderFoot(); const id = S.run; S.timer = setTimeout(() => page(id), 140); }
  function retry() { if (S.fail === 'rate') return resume(); run({ quiet: true, keep: true }); }
  const complete = () => !S.fail && !S.reading && S.read >= S.matched.length;
  const coverage = () => (S.read >= S.matched.length && !S.fromKnown ? S.from : S.read ? entries[S.matched[S.read - 1]]._t : S.to);

  // ---- changing the question --------------------------------------------------------------------
  function topParts() { return S.tree.type === 'all' ? [] : S.tree.type === 'and' ? S.tree.parts.slice() : [S.tree]; }
  const partsText = (list) => list.map((p) => LQL.text(p)).join('\n');
  function addCond(fragment) { setQuery(S.query ? S.query + '\n' + fragment : fragment); }
  function replaceCond(test, fragment) { const rest = topParts().filter((p) => !test(p)); setQuery(partsText(rest) + (fragment ? (rest.length ? '\n' : '') + fragment : '')); }
  const isSev = (p) => p.type === 'cmp' && p.path === 'severity';
  const isSource = (p) => p.type === 'cmp' && SOURCE_PATH.test(p.path) && p.op === '=';
  const currentSev = () => { const p = topParts().find(isSev); return p && p.op === '>=' ? String(p.value.value).toUpperCase() : p ? 'other' : ''; };
  const currentSource = () => { const p = topParts().find(isSource); return p ? p.value.value : ''; };
  function fieldCond(path, value, negate) {
    const v = typeof value === 'number' || typeof value === 'boolean' || (path === 'severity') ? String(value) : '"' + String(value).replace(/\\/g, '\\\\').replace(/"/g, '\\"').replace(/\n/g, '\\n') + '"';
    return (negate ? '-' : '') + path + '=' + v;
  }
  function setRange(r) { S.live && stopLive(); S.range = r; run({ quiet: true, keep: true }); }
  function zoom(from, to) { setRange({ kind: 'abs', from, to, back: S.range.kind === 'abs' ? S.range.back : S.range }); }

  // ---- the frame, built once per layout ------------------------------------------------------------
  function build() {
    const app = $('.app');
    app.dataset.theme = S.theme; app.dataset.layout = S.layout; app.classList.toggle('narrow', S.width === '1000');
    $('.stage').style.setProperty('--frame', S.width === 'full' ? 'none' : S.width + 'px');
    app.replaceChildren(
      h('div', { class: 'top' },
        h('div', { class: 'path' }, icon('folder'), h('span', { class: 'name' }, 'Northwind Production'), h('span', { class: 'muted hide-narrow' }, PROJECT), icon('updown'), h('span', { class: 'badge prod' }, 'PRODUCTION'), h('span', { class: 'quiet' }, '/'), h('span', {}, 'Logs')),
        h('div', { class: 'right' }, h('span', { class: 'muted hide-narrow', style: 'display:flex;gap:6px;align-items:center' }, icon('lock'), 'Read-only'), h('div', { class: 'find' }, icon('search'), 'Find anything', h('kbd', {}, '⌘K')))),
      h('div', { class: 'rail' }, h('div', { title: 'Spanner' }, icon('db')), h('div', { title: 'Storage' }, icon('box')), h('div', { title: 'IAM' }, icon('shield')), h('div', { class: 'on', title: 'Logs' }, icon('logs')), h('div', { style: 'margin-top:auto', title: 'Settings' }, icon('gear'))),
      h('div', { class: 'tool' },
        h('div', { class: 'toolbar' }),
        h('div', { class: 'chart' }),
        h('div', { class: 'noticeslot' }),
        h('div', { class: 'body' },
          S.layout !== 'C' && h('div', { class: 'facets', 'aria-label': S.layout === 'B' ? 'Fields' : 'Filters' }),
          h('div', { class: 'main' },
            h('div', { class: 'head' }),
            h('div', { class: 'list', tabindex: '0', id: 'lines', 'aria-label': 'Log lines', onscroll: onScroll, onkeydown: listKey }, h('div', { class: 'space' })),
            h('div', { class: 'foot' })),
          h('div', { class: 'panel', hidden: true }))),
      h('div', { class: 'toasts' }));
    buildToolbar();
    renderAll();
  }

  function buildToolbar() {
    const editor = S.layout === 'B' || S.textMode;
    const bar = h('div', { class: 'bar' },
      h('div', { class: 'field', onclick: (ev) => { if (ev.target.classList.contains('field')) $('.bar .entry').focus(); } }),
      h('div', { class: 'errslot' }));
    const tb = $('.toolbar');
    tb.replaceChildren(
      bar,
      S.layout !== 'A' && h('div', { class: 'seg sevseg', role: 'group', 'aria-label': 'Least severity' }),
      S.layout !== 'A' && h('div', { style: 'position:relative' }, h('button', { class: 'btn srcbtn', id: 'source', onclick: (ev) => togglePop('source', ev.currentTarget.parentNode, sourcePop) })),
      h('div', { style: 'position:relative' }, h('button', { class: 'btn timebtn', id: 'time', 'aria-label': 'Time', onclick: (ev) => togglePop('time', ev.currentTarget.parentNode, timePop) })),
      h('button', { class: 'btn livebtn', id: 'live', 'aria-pressed': 'false', title: 'Show new lines as they arrive (L)', onclick: toggleLive }, h('span', { class: 'livedot' }), 'Live'),
      h('div', { style: 'position:relative' }, h('button', { class: 'btn plain', id: 'view', title: 'How the lines look', 'aria-label': 'View', onclick: (ev) => togglePop('view', ev.currentTarget.parentNode, viewPop, true) }, icon('view'), h('span', { class: 'hide-narrow' }, 'View'))),
      h('div', { style: 'position:relative' }, h('button', { class: 'btn plain', id: 'share', 'aria-label': 'Share', title: 'Copy a link, the query or a gcloud command', onclick: (ev) => togglePop('share', ev.currentTarget.parentNode, sharePop, true) }, icon('link'), h('span', { class: 'hide-narrow' }, 'Share'))),
      h('button', { class: 'btn', id: 'export', onclick: () => P.exportDialog() }, icon('export'), 'Export'),
      S.layout === 'B' && h('button', { class: 'btn primary', id: 'run', title: '⌘ Enter', onclick: () => applyEditor() }, 'Run query'));
    void editor;
    renderBar();
  }

  // ---- the search --------------------------------------------------------------------------------
  let cur = 0, options = [];
  function renderBar() {
    const bar = $('.bar'); if (!bar) return;
    const field = $('.field', bar);
    const editor = S.layout === 'B' || S.textMode;
    const had = document.activeElement && document.activeElement.classList.contains('entry');
    const keep = had ? document.activeElement.value : null;
    const tail = h('div', { class: 'tail' },
      S.query && h('button', { class: 'iconbtn', title: S.saved.some((s) => s.q === S.query) ? 'Saved. Click to remove' : 'Save this search', 'aria-label': 'Save this search', style: S.saved.some((s) => s.q === S.query) ? 'color:var(--accent)' : '', onclick: toggleSaved }, icon('star')),
      S.layout !== 'B' && h('button', { class: 'iconbtn', id: 'as-text', title: editor ? 'Show as chips' : 'Show as query text, as in Google Cloud', 'aria-label': 'Query text', 'aria-pressed': String(editor), style: editor ? 'color:var(--accent)' : '', onclick: () => { S.textMode = !S.textMode; if (!S.textMode && LQL.chips(S.tree) === null) { S.textMode = true; P.toast('This query has brackets or OR in it, so it stays as text.'); } renderBar(); $('.bar .entry').focus(); } }, icon('code')),
      S.query && h('button', { class: 'iconbtn', title: 'Clear the search', 'aria-label': 'Clear the search', onclick: () => { S.textMode = false; setQuery(''); $('.bar .entry').focus(); } }, icon('x')));
    if (editor) {
      const ta = h('textarea', { class: 'entry', id: 'query', spellcheck: 'false', 'aria-label': 'Query', placeholder: 'A query in Google\'s language, for example\nresource.type="cloud_run_revision"\nseverity>=ERROR', onkeydown: editorKey, onfocus: () => bar.classList.add('focus'), onblur: () => bar.classList.remove('focus') });
      ta.value = keep !== null && field.querySelector('textarea') ? keep : S.error ? S.errorText || S.query : S.query;
      ta.rows = Math.max(3, ta.value.split('\n').length);
      field.replaceChildren(h('span', { style: 'align-self:flex-start;margin-top:5px;color:var(--quiet)' }, icon('code')), ta, tail);
    } else {
      const chips = (LQL.chips(S.tree) || []).map((c, i) => h('span', { class: 'chip' + (c.tree.type === 'not' ? ' neg' : ''), title: c.text }, h('span', { class: 't' }, chipLabel(c.tree)), h('button', { 'aria-label': 'Remove ' + c.text, onclick: () => { const list = topParts(); list.splice(i, 1); setQuery(partsText(list)); $('.bar .entry').focus(); } }, icon('x'))));
      const input = h('input', { class: 'entry', id: 'search', autocomplete: 'off', spellcheck: 'false', 'aria-label': 'Search the logs', placeholder: chips.length ? 'Add words or a field' : 'Search the logs: words, a request id, or a field such as status', oninput: () => { cur = 0; openBarPop(); }, onkeydown: barKey, onfocus: () => { bar.classList.add('focus'); openBarPop(); }, onblur: () => { bar.classList.remove('focus'); setTimeout(() => { if (!bar.contains(document.activeElement)) closePop('bar'); }, 120); } });
      if (keep !== null) input.value = keep;
      field.replaceChildren(h('span', { style: 'color:var(--quiet);display:grid' }, icon('search')), chips, input, tail);
    }
    bar.classList.toggle('bad', !!S.error);
    $('.errslot', bar).replaceChildren(S.error ? h('div', { class: 'err', role: 'alert' }, h('b', {}, 'This query can\'t be read. '), S.error.message, ' ', h('span', { class: 'mono' }, where(S.error)), ' The lines below still belong to the query before.') : '');
    if (had) $('.bar .entry').focus();
    // the controls beside it
    const seg = $('.sevseg');
    if (seg) { const now = currentSev(); seg.replaceChildren(...[['', 'All'], ['INFO', 'Info'], ['WARNING', 'Warnings'], ['ERROR', 'Errors']].map(([v, word]) => h('button', { class: now === v ? 'on' : '', 'aria-pressed': String(now === v), title: v ? `${word} and worse` : 'Every severity', id: 'sev-' + (v || 'all').toLowerCase(), onclick: () => replaceCond(isSev, v ? 'severity>=' + v : '') }, v && v !== 'INFO' ? sevEl(v).firstChild : null, word))); }
    const sb = $('.srcbtn'); if (sb) sb.replaceChildren(currentSource() || 'All sources', icon('down'));
    const tbn = $('.timebtn'); if (tbn) tbn.replaceChildren(icon('clock'), rangeLabel(), icon('down'));
    const lb = $('.livebtn'); if (lb) { lb.classList.toggle('on', S.live); lb.setAttribute('aria-pressed', String(S.live)); lb.lastChild.textContent = S.live ? 'Stop live' : 'Live'; }
  }
  function where(err) { const text = S.errorText || S.query; const line = text.slice(0, err.at).split('\n').length; const around = text.slice(Math.max(0, err.at - 12), err.at + 18).replace(/\n/g, ' '); return `Line ${line}: …${around}…`; }
  function applyEditor() { const ta = $('.bar textarea'); if (!ta) return; S.errorText = ta.value; S.query = ta.value.trim(); run(); if (!S.error) { S.errorText = null; if (S.layout !== 'B' && LQL.chips(S.tree) !== null) { /* stays as text until the user switches */ } renderBar(); } }
  function editorKey(ev) {
    if (ev.key === 'Enter' && (ev.metaKey || ev.ctrlKey || (S.layout !== 'B' && !ev.shiftKey))) { ev.preventDefault(); applyEditor(); }
    if (ev.key === 'Escape') { ev.currentTarget.blur(); $('.list').focus(); }
    ev.stopPropagation();
  }
  function suggestions(text) {
    const out = [];
    const t = text.trim().toLowerCase();
    if (!t) {
      S.recent.slice(0, 4).forEach((q) => out.push({ head: 'Recent', label: q.replace(/\n/g, '  '), mono: true, run: q }));
      S.saved.forEach((s) => out.push({ head: 'Saved', label: s.name, q: s.q, run: s.q }));
      SUGGESTED.forEach((s) => out.push({ head: 'Try', label: s.name, q: s.q, run: s.q }));
      return out;
    }
    const m = /^(-?)([A-Za-z_][\w."/@-]*)(=|:)(.*)$/.exec(text.trim());
    if (m && (fieldName(m[2]) || m[2].includes('.') || m[2] === 'severity')) {
      const want = m[4].replace(/^"/, '').toLowerCase();
      valuesOf(m[2]).filter(([v]) => String(v).toLowerCase().includes(want)).slice(0, 8).forEach(([v, n]) => out.push({ head: (fieldName(m[2]) || m[2]) + ' is', label: String(v), right: count(n, 'line'), add: fieldCond(m[2], v, !!m[1]) }));
    }
    out.push({ head: 'Search', label: `Lines with “${text.trim()}”`, right: 'Enter', add: text.trim(), raw: true });
    const facet = facetCounts();
    const hit = (s) => String(s).toLowerCase().includes(t);
    Object.keys(SEV_PHRASE).filter((s) => hit(s) || hit(SEV_PHRASE[s])).slice(0, 2).forEach((s) => out.push({ head: 'Filters', label: SEV_PHRASE[s], q: 'severity>=' + s, sev: s }));
    facet.source.filter(([v]) => hit(v)).slice(0, 4).forEach(([v, n, e]) => out.push({ head: 'Filters', label: [h('span', { class: 'quiet' }, fieldName(sourceCond(e).split('=')[0]) + ' '), v], right: count(n, 'line'), source: sourceCond(e) }));
    if (/^[1-5]\d\d$/.test(t)) out.push({ head: 'Filters', label: [h('span', { class: 'quiet' }, 'Status '), t], add: 'httpRequest.status=' + t });
    if (/^(get|post|put|delete|patch)$/.test(t)) out.push({ head: 'Filters', label: [h('span', { class: 'quiet' }, 'Method '), t.toUpperCase()], add: 'httpRequest.requestMethod="' + t.toUpperCase() + '"' });
    FIELDS.filter((f) => hit(f.name) || hit(f.path)).slice(0, 5).forEach((f) => out.push({ head: 'Fields', label: f.name, q: f.path, complete: f.path + '=' }));
    return out;
  }
  function valuesOf(path) {
    const seen = new Map();
    const n = Math.min(S.read, 20000);
    for (let i = 0; i < n; i++) { let v = LQL.read(entries[S.matched[i]], path); if (v === undefined || typeof v === 'object') continue; seen.set(v, (seen.get(v) || 0) + 1); }
    if (path === 'severity') LOGS.SEVERITIES.forEach((s) => seen.has(s) || seen.set(s, 0));
    return [...seen.entries()].sort((a, b) => b[1] - a[1]);
  }
  function openBarPop() {
    const bar = $('.bar'), input = $('.bar input'); if (!input) return;
    options = suggestions(input.value);
    closePop('bar');
    if (!options.length) return;
    if (cur >= options.length) cur = 0;
    let head = null;
    const pop = h('div', { class: 'pop', 'data-pop': 'bar', role: 'listbox', id: 'suggestions', onmousedown: (ev) => ev.preventDefault() }, options.map((o, i) => [
      o.head !== head && (head = o.head, h('h6', {}, o.head)),
      h('div', { class: 'item' + (i === cur && input.value ? ' cur' : ''), role: 'option', onclick: () => choose(o) }, o.sev && sevEl(o.sev).firstChild, h('span', { class: o.mono ? 'q' : '' }, o.label), o.q && h('span', { class: 'q' }, o.q.replace(/\n/g, '  ')), h('span', { class: 'r' }, o.right || '')),
    ]), h('div', { class: 'sep' }), h('div', { class: 'item small quiet' }, 'Google\'s query language works here too. Paste a query and press Enter.'));
    bar.append(pop);
  }
  function choose(o) {
    const input = $('.bar input');
    if (o.complete) { input.value = o.complete; cur = 0; openBarPop(); input.focus(); return; }
    input.value = '';
    if (o.run !== undefined) setQuery(o.run); else if (o.sev) replaceCond(isSev, o.q); else if (o.source) replaceCond(isSource, o.source); else if (o.raw) commit(o.add); else addCond(o.add || o.q);
    closePop('bar'); input.blur(); $('.list').focus();
  }
  // What is typed is first tried as Google's language. Plain words become a search for those words.
  function commit(text) {
    text = text.trim(); if (!text) return;
    let fragment = text;
    try { const t = LQL.parse(text); if (t.type === 'and' && t.parts.every((p) => p.type === 'text' && !p.quoted)) fragment = '"' + text.replace(/"/g, '\\"') + '"'; } catch (e) { fragment = '"' + text.replace(/\\/g, '\\\\').replace(/"/g, '\\"') + '"'; }
    if (/^[\s\S]*\n/.test(text) || text.length > 60) setQuery(S.query ? S.query + '\n' + text : text); else addCond(fragment);
  }
  function barKey(ev) {
    const input = ev.currentTarget;
    ev.stopPropagation();
    if (ev.key === 'ArrowDown') { ev.preventDefault(); cur = Math.min(options.length - 1, input.value || cur ? cur + 1 : 0); if (!input.value) input.dataset.nav = '1'; markCur(); }
    else if (ev.key === 'ArrowUp') { ev.preventDefault(); cur = Math.max(0, cur - 1); markCur(); }
    else if (ev.key === 'Enter') { ev.preventDefault(); const o = options[cur]; if (o && (input.value ? !(/[=:<>]/.test(input.value) && !o.add && !o.source && !o.sev) : input.dataset.nav)) { delete input.dataset.nav; choose(o.raw || !input.value || o.add || o.source || o.sev || o.complete ? o : options.find((x) => x.raw)); } else if (input.value) { commit(input.value); input.value = ''; closePop('bar'); } }
    else if (ev.key === 'Tab' && input.value && options[cur] && options[cur].complete) { ev.preventDefault(); choose(options[cur]); }
    else if (ev.key === 'Backspace' && !input.value && S.query) { const list = topParts(); list.pop(); setQuery(partsText(list)); input.focus(); }
    else if (ev.key === 'Escape') { if (input.value) { input.value = ''; openBarPop(); } else { input.blur(); closePop('bar'); $('.list').focus(); } }
  }
  function markCur() { document.querySelectorAll('[data-pop=bar] .item[role=option]').forEach((el, i) => { el.classList.toggle('cur', i === cur); if (i === cur) el.scrollIntoView({ block: 'nearest' }); }); }
  document.addEventListener('paste', (ev) => { const input = $('.bar input'); if (document.activeElement !== input) return; const text = (ev.clipboardData || window.clipboardData).getData('text'); if (text.includes('\n')) { ev.preventDefault(); input.value = ''; setQuery(S.query ? S.query + '\n' + text : text); } });
  function toggleSaved() { const i = S.saved.findIndex((s) => s.q === S.query); if (i >= 0) { S.saved.splice(i, 1); P.toast('Removed from the saved searches'); } else { const c = LQL.chips(S.tree); S.saved.unshift({ name: c ? c.map((x) => { const l = chipLabel(x.tree); return (x.tree.type === 'not' ? 'not ' : '') + (typeof l === 'string' ? l : l.map((y) => y.textContent || y).join('')); }).join(', ') : S.query.split('\n')[0], q: S.query }); P.toast('Saved. It is in the list under the search.'); } renderBar(); }

  // ---- small lists that open under a button -----------------------------------------------------------
  function closePop(name) { document.querySelectorAll('[data-pop' + (name ? '=' + name : '') + ']').forEach((el) => el.remove()); if (!name || S.openPop === name) S.openPop = null; }
  function togglePop(name, anchor, make, right) {
    const was = S.openPop === name; closePop(); if (was) return;
    const pop = h('div', { class: 'pop', 'data-pop': name, style: `top:calc(100% + 4px);${right ? 'right:0' : 'left:0'}` }, make());
    anchor.append(pop); S.openPop = name;
    const first = pop.querySelector('.item[tabindex]'); first && first.focus();
  }
  document.addEventListener('mousedown', (ev) => { if (S.openPop && S.openPop !== 'bar' && !ev.target.closest('[data-pop]') && !ev.target.closest('.btn')) closePop(); const m = $('.menu'); if (m && !m.contains(ev.target)) m.remove(); });
  const item = (label, fn, extra) => h('div', Object.assign({ class: 'item' + (extra && extra.on ? ' on' : ''), tabindex: '0', role: 'menuitem', onclick: () => { closePop(); fn(); }, onkeydown: (ev) => { if (ev.key === 'Enter' || ev.key === ' ') { ev.preventDefault(); closePop(); fn(); } else if (ev.key === 'ArrowDown') { ev.preventDefault(); let n = ev.currentTarget.nextElementSibling; while (n && !n.matches('.item[tabindex]')) n = n.nextElementSibling; n && n.focus(); } else if (ev.key === 'ArrowUp') { ev.preventDefault(); let n = ev.currentTarget.previousElementSibling; while (n && !n.matches('.item[tabindex]')) n = n.previousElementSibling; n && n.focus(); } else if (ev.key === 'Escape') closePop(); ev.stopPropagation(); } }, extra && extra.id ? { id: extra.id } : {}), label, extra && extra.right ? h('span', { class: 'r' }, extra.right) : null);
  function timePop() {
    const [from, to] = bounds();
    const local = (t) => { const d = new Date(t - new Date(t).getTimezoneOffset() * 60000); return d.toISOString().slice(0, 19); };
    const a = h('input', { type: 'datetime-local', step: '1', value: local(from), 'aria-label': 'From', class: 'btn', style: 'width:100%' });
    const b = h('input', { type: 'datetime-local', step: '1', value: local(to), 'aria-label': 'To', class: 'btn', style: 'width:100%' });
    return [
      S.range.kind === 'abs' && S.range.back && item(['← Back to last ', rangeWord(S.range.back.minutes || 60)], () => setRange(S.range.back)),
      RANGES.map((m) => item('Last ' + rangeWord(m), () => setRange({ kind: 'last', minutes: m }), { on: !S.live && S.range.kind === 'last' && S.range.minutes === m, id: 'last-' + m })),
      h('div', { class: 'sep' }), h('h6', {}, 'From and to'),
      h('div', { style: 'padding:4px 8px;display:flex;flex-direction:column;gap:6px', onkeydown: (ev) => ev.stopPropagation() }, a, b, h('button', { class: 'btn', onclick: () => { closePop(); const f = Date.parse(a.value), t = Date.parse(b.value); if (f < t) zoom(f, t); else P.toast('"From" must be before "To".'); } }, 'Show this time')),
      h('div', { class: 'sep' }), h('div', { class: 'item small quiet' }, `Times are in ${zone()}. Drag over the chart to pick a time.`),
    ];
  }
  function sourcePop() {
    const now = currentSource();
    return [item('All sources', () => replaceCond(isSource, ''), { on: !now }), h('div', { class: 'sep' }), facetCounts().source.map(([v, n, e]) => item([v, ' ', h('span', { class: 'quiet small' }, fieldName(sourceCond(e).split('=')[0]))], () => replaceCond(isSource, sourceCond(e)), { on: now === v, right: nf.format(n) })), h('div', { class: 'sep' }), h('div', { class: 'item small quiet' }, basis())];
  }
  function viewPop() {
    const tick = (on) => (on ? '✓' : '');
    return [
      item('Wrap long lines', () => { S.wrap = !S.wrap; renderResults(); }, { right: tick(S.wrap) }),
      item('Closer lines', () => { S.compact = !S.compact; renderResults(); }, { right: tick(S.compact) }),
      item('Times in UTC', () => { S.utc = !S.utc; renderAll(); }, { right: tick(S.utc) }),
      S.columns.length ? [h('div', { class: 'sep' }), h('h6', {}, 'Columns you added'), S.columns.map((c) => item(['Remove ', h('span', { class: 'q' }, c)], () => { S.columns = S.columns.filter((x) => x !== c); renderResults(); }))] : null,
      h('div', { class: 'sep' }), item('Keyboard shortcuts', () => P.keysDialog(), { right: '?' }),
    ];
  }
  function sharePop() {
    const q = S.query.replace(/\n/g, ' AND ');
    const fresh = S.range.kind === 'last' ? ` --freshness=${S.range.minutes}m` : '';
    const stamp = S.range.kind === 'abs' ? `${q ? ' AND ' : ''}timestamp>="${new Date(S.from).toISOString()}" AND timestamp<="${new Date(S.to).toISOString()}"` : '';
    return [
      item('Copy a link to this view', () => P.copy(`gcloud-ui://logs/${PROJECT}?q=${encodeURIComponent(S.query)}&${S.range.kind === 'last' ? 'last=' + S.range.minutes + 'm' : 'from=' + new Date(S.from).toISOString() + '&to=' + new Date(S.to).toISOString()}`, 'Copied the link. It opens this search and this time.'), { id: 'copy-link' }),
      item('Copy the query', () => P.copy(S.query + (stamp ? '\n' + stamp.replace(/^ AND /, '') : ''), 'Copied the query. It also works in Google Cloud\'s Logs Explorer.'), { id: 'copy-query' }),
      item('Copy as a gcloud command', () => P.copy(`gcloud logging read '${(q + stamp).replace(/'/g, `'\\''`)}' --project=${PROJECT}${fresh} --limit=1000 --format=json`, 'Copied the gcloud command.'), { id: 'copy-gcloud' }),
      h('div', { class: 'sep' }), h('div', { class: 'item small quiet' }, 'In the app: also "Open in Google Cloud console".'),
    ];
  }

  // ---- counting ----------------------------------------------------------------------------------------
  let facetCache = { key: '', value: null };
  function facetCounts() {
    const key = S.run + ':' + S.read + ':' + S.matched.length;
    if (facetCache.key === key) return facetCache.value;
    const maps = { severity: new Map(), source: new Map(), type: new Map(), log: new Map() };
    const bump = (m, k, e) => { const x = m.get(k); if (x) x[1]++; else m.set(k, [k, 1, e]); };
    for (let i = 0; i < S.read; i++) { const e = entries[S.matched[i]]; bump(maps.severity, e.severity, e); bump(maps.source, e._src, e); bump(maps.type, e.resource.type, e); bump(maps.log, logId(e), e); }
    const sorted = (m) => [...m.values()].sort((a, b) => b[1] - a[1]);
    const value = { severity: [...maps.severity.values()].sort((a, b) => RANK[b[0]] - RANK[a[0]]), source: sorted(maps.source), type: sorted(maps.type), log: sorted(maps.log) };
    facetCache = { key, value };
    return value;
  }
  const basis = () => (complete() ? `Counted in all ${count(S.read, 'line')} of ${inWords()}.` : `Counted in the ${count(S.read, 'line')} read so far, back to ${clock(coverage())}.`);
  function renderFacets() {
    const box = $('.facets'); if (!box) return;
    const f = facetCounts();
    const google = S.layout === 'B';
    const group = (title, rows, cond, isOn, test) => [h('h6', {}, title), rows.slice(0, 9).map(([v, n, e]) => h('div', { class: 'f' + (isOn(v) ? ' on' : ''), role: 'button', tabindex: '0', title: cond(v, e), onclick: () => (isOn(v) ? replaceCond(test, '') : replaceCond(test, cond(v, e))), onkeydown: (ev) => { if (ev.key === 'Enter') ev.currentTarget.click(); } },
      title === 'Severity' ? sevEl(v) : h('span', { class: 'n' }, v), h('button', { class: 'iconbtn hide', title: 'Hide these lines', 'aria-label': 'Hide ' + v, onclick: (ev) => { ev.stopPropagation(); addCond('-' + cond(v, e)); } }, icon('minus')), h('span', { class: 'c' }, nf.format(n))))];
    const one = (path) => (p) => p.type === 'cmp' && p.path === path && p.op === '=';
    const has = (path) => (v) => topParts().some((p) => p.type === 'cmp' && p.path === path && p.op === '=' && p.value.value === v);
    box.replaceChildren(
      S.fail && !S.read ? h('div', { class: 'basis', style: 'padding-top:12px' }, 'Nothing could be counted.') : [
        group('Severity', f.severity, (v) => 'severity=' + v, has('severity'), one('severity')),
        group(google ? 'Service or resource' : 'Source', f.source, (v, e) => sourceCond(e), (v) => currentSource() === v, isSource),
        group('Resource type', f.type, (v) => `resource.type="${v}"`, has('resource.type'), one('resource.type')),
        group('Log name', f.log, (v, e) => `logName="${e.logName}"`, (v) => topParts().some((p) => p.type === 'cmp' && p.path === 'logName' && decodeURIComponent(p.value.value).endsWith('/logs/' + v)), one('logName')),
        h('div', { class: 'basis', style: 'margin-top:12px' }, basis())]);
  }

  // ---- the chart ---------------------------------------------------------------------------------------
  const BUCKETS = 72;
  function renderChart() {
    const box = $('.chart'); if (!box) return;
    const from = S.from, to = S.to, span = Math.max(1, to - from), step = span / BUCKETS;
    const err = new Uint32Array(BUCKETS), warn = new Uint32Array(BUCKETS), rest = new Uint32Array(BUCKETS);
    for (let i = 0; i < S.read; i++) { const e = entries[S.matched[i]]; const b = Math.min(BUCKETS - 1, Math.max(0, Math.floor((e._t - from) / step))); if (e._sev >= 500) err[b]++; else if (e._sev >= 400) warn[b]++; else rest[b]++; }
    let max = 1; for (let b = 0; b < BUCKETS; b++) max = Math.max(max, err[b] + warn[b] + rest[b]);
    const cov = coverage();
    const unreadUntil = complete() ? -1 : Math.floor((cov - from) / step);
    const bars = h('div', { class: 'bars', role: 'img', 'aria-label': `Lines over time in ${inWords()}. Drag to pick a time.` });
    for (let b = 0; b < BUCKETS; b++) {
      const total = err[b] + warn[b] + rest[b];
      const unread = b < unreadUntil || (S.fail && !S.read) || (S.fromKnown);
      const scale = (n) => (n ? Math.max(2, (n / max) * 46) : 0);
      bars.append(h('div', { class: 'b' + (unread && !total ? ' unread' : ''), 'data-b': b }, h('i', { class: 'o', style: `height:${scale(rest[b])}px` }), h('i', { class: 'w', style: `height:${scale(warn[b])}px` }), h('i', { class: 'e', style: `height:${scale(err[b])}px` })));
    }
    const wide = span > 20 * 3600000;
    const tickAt = (f) => { const t = from + span * f; return (wide && (f === 0 || f === 1) ? day(t) + ' ' : '') + (span < 20 * 60000 ? clock(t) : hm(t)); };
    box.replaceChildren(bars, h('div', { class: 'axis' }, [0, 0.25, 0.5, 0.75, 1].map((f) => h('span', {}, tickAt(f)))),
      S.fromKnown ? h('div', { class: 'unreadnote' }, 'Only lines read before') : unreadUntil > 3 ? h('div', { class: 'unreadnote' }, S.reading ? 'Reading older lines…' : `Not read yet before ${clock(cov)}`) : null);
    // pointing and dragging
    let start = null, sel = null, tip = null;
    const at = (ev) => { const r = bars.getBoundingClientRect(); return Math.min(1, Math.max(0, (ev.clientX - r.left) / r.width)); };
    bars.onmousemove = (ev) => {
      const f = at(ev), b = Math.min(BUCKETS - 1, Math.floor(f * BUCKETS));
      tip && tip.remove();
      const total = err[b] + warn[b] + rest[b];
      const unread = b < unreadUntil && !total;
      tip = h('div', { class: 'tip', style: `left:${ev.clientX - box.getBoundingClientRect().left}px` }, start !== null ? `${clock(from + span * Math.min(start, f))} to ${clock(from + span * Math.max(start, f))}` : [h('span', { class: 'num' }, `${clock(from + step * b)}  `), unread ? 'not read yet' : [count(total, 'line'), err[b] ? `, ${count(err[b], 'error')}` : '', warn[b] ? `, ${count(warn[b], 'warning')}` : '']]);
      box.append(tip);
      if (start !== null) { sel && sel.remove(); const a = Math.min(start, f), z = Math.max(start, f); sel = h('div', { class: 'sel', style: `left:${a * 100}%;width:${(z - a) * 100}%` }); bars.append(sel); }
    };
    bars.onmouseleave = () => { tip && tip.remove(); tip = null; };
    bars.onmousedown = (ev) => { start = at(ev); ev.preventDefault(); const up = (e2) => { document.removeEventListener('mouseup', up); const f = at(e2); const a = Math.min(start, f), z = Math.max(start, f); start = null; sel && sel.remove(); if (z - a < 0.012) { const b = Math.floor(f * BUCKETS); zoom(Math.floor(from + step * Math.max(0, b - 1)), Math.ceil(from + step * Math.min(BUCKETS, b + 2))); } else zoom(Math.floor(from + span * a), Math.ceil(from + span * z)); }; document.addEventListener('mouseup', up); };
  }

  // ---- the one bar about what is old or missing ---------------------------------------------------------
  function renderNotice() {
    const slot = $('.noticeslot'); if (!slot) return;
    if (!S.fail || !S.read) { slot.replaceChildren(); return; }
    const f = FAILS[S.fail];
    const tail = S.fromKnown ? `Google can't be asked now, so these are only the ${count(S.read, 'line')} read before that match. There may be more.`
      : S.read < S.matched.length || S.fail === 'rate' || S.fail === 'google' ? `What is below is complete from ${clock(coverage())} to ${clock(S.to)}. Older lines are not read.` : `The lines below were read ${ago(Date.now() - S.readAt)}.`;
    slot.replaceChildren(h('div', { class: 'notice ' + (S.fail === 'rate' ? 'warn' : 'fail'), role: 'status' }, icon(S.fail === 'rate' ? 'warning' : 'error'),
      h('div', { class: 'words' }, h('b', {}, f.title + '. '), S.fail === 'rate' ? `Reading goes on by itself in ${S.rateLeft} s. ` : f.todo + ' ', tail, h('details', {}, h('summary', {}, 'What Google said'), h('pre', {}, f.raw))),
      h('button', { class: 'btn', id: 'retry', onclick: retry }, f.button)));
  }

  // ---- the lines -----------------------------------------------------------------------------------------
  const INLINE = 400;
  const rowH = () => (S.wrap ? 66 : S.compact ? 26 : 32);
  const before = (i) => { let n = 0; for (const x of S.expanded) if (x < i) n++; return n; };
  const topOf = (i) => i * rowH() + before(i) * INLINE;
  function indexAt(y) { const H = rowH(); let i = Math.floor(y / H); if (!S.expanded.length) return i; for (const x of S.expanded) { const t = topOf(x); if (y < t + H) return Math.min(x, Math.max(0, Math.floor((y - before(x) * INLINE) / H))); if (y < t + H + INLINE) return x; } return Math.max(0, Math.floor((y - S.expanded.length * INLINE) / H)); }
  let highlight = null;
  function terms() { const out = []; const walk = (p) => { if (p.type === 'text') out.push(p.value); else if (p.type === 'cmp' && (p.op === ':' || p.op === '=') && p.value.value && /textPayload|message|error/.test(p.path)) out.push(p.value.value); else if (p.type === 'fn' && p.name.toLowerCase() === 'search') out.push(p.args[p.args.length - 1].value); else if (p.parts) p.parts.forEach(walk); else if (p.part && p.type !== 'not') walk(p.part); }; walk(S.tree); return out.filter((t) => t.length > 1); }
  function marked(text) {
    if (!highlight) return text;
    const out = []; let last = 0, m; highlight.lastIndex = 0;
    while ((m = highlight.exec(text)) && out.length < 40) { if (m.index > last) out.push(text.slice(last, m.index)); out.push(h('mark', {}, m[0])); last = m.index + m[0].length; if (!m[0].length) break; }
    out.push(text.slice(last));
    return out;
  }
  function rowEl(i) {
    const e = entries[S.matched[i]];
    const wide = S.to - S.from > 20 * 3600000;
    const nl = e._m.indexOf('\n');
    const first = S.wrap ? e._m.slice(0, 600) : nl < 0 ? e._m.slice(0, 400) : e._m.slice(0, nl);
    const more = !S.wrap && nl >= 0 ? e._m.split('\n').length - 1 : 0;
    const open = S.layout === 'B' && S.expanded.includes(i);
    return h('div', { class: 'row' + (S.sel === e ? ' sel' : '') + (i < S.fresh ? ' new' : ''), style: `top:${topOf(i)}px`, 'data-i': i, role: 'row', id: 'line-' + i, 'aria-selected': String(S.sel === e), 'aria-label': `${sevWord(e.severity)}, ${clock(e._t)}, ${e._src}: ${first.slice(0, 120)}` },
      S.layout === 'B' && h('div', { class: 'chev' }, icon(open ? 'down' : 'right')),
      h('div', { class: 'c-sev' }, sevEl(e.severity)),
      h('div', { class: 'c-time' + (wide ? ' wide' : ''), title: new Date(e._t).toISOString() + ' (UTC)' }, (wide ? day(e._t) + ' ' : '') + clock(e._t, true)),
      h('div', { class: 'c-src', title: e.resource.type }, e._src),
      S.columns.map((c) => { const v = LQL.read(e, c); return h('div', { class: 'c-x' }, v === undefined ? h('span', { class: 'quiet' }, '–') : typeof v === 'object' ? JSON.stringify(v).slice(0, 80) : String(v)); }),
      h('div', { class: 'c-msg' }, h('span', { class: 'txt' }, marked(first)), more ? h('span', { class: 'more' }, `+${more} lines`) : null));
  }
  function renderHead() {
    const wide = S.to - S.from > 20 * 3600000;
    $('.head').replaceChildren(S.layout === 'B' && h('div', { class: 'chev', style: 'width:22px;padding:0' }), h('div', { class: 'c-sev' }, 'Severity'), h('div', { class: 'c-time' + (wide ? ' wide' : '') }, `Time, newest first`), h('div', { class: 'c-src' }, 'Source'),
      S.columns.map((c) => h('div', { class: 'c-x', title: c }, h('span', {}, c.split('.').pop()), h('button', { class: 'iconbtn', 'aria-label': 'Remove the column ' + c, onclick: () => { S.columns = S.columns.filter((x) => x !== c); renderResults(); } }, icon('x')))),
      h('div', { class: 'c-msg' }, 'Message'));
  }
  function renderList() {
    const list = $('.list'), space = $('.space', list);
    list.classList.toggle('wrap', S.wrap);
    list.style.setProperty('--row-h', rowH() + 'px');
    const old = list.querySelector('.state, .skel, .newpill'); old && old.remove();
    document.querySelectorAll('.list > .state, .list > .skel, .list > .newpill').forEach((el) => el.remove());
    if (!S.read) {
      space.style.height = '0px'; space.replaceChildren();
      if (S.fail) { const f = FAILS[S.fail]; list.append(h('div', { class: 'state', role: 'alert' }, h('span', { style: 'color:var(--danger)' }, icon('error')), h('h3', {}, f.title), h('p', {}, f.todo + (S.known.size ? ' Nothing that was read before matches this search, but there may be lines that do.' : ' No lines could be read, so this says nothing about what is in the logs.')), h('div', { class: 'acts' }, h('button', { class: 'btn', id: 'retry', onclick: retry }, f.button), S.fail === 'denied' && h('button', { class: 'btn', onclick: () => P.copy(`Please give me the role Logs Viewer (roles/logging.viewer) on the project ${PROJECT}.`, 'Copied what to ask for.') }, 'Copy what to ask for')), h('details', { class: 'small quiet' }, h('summary', {}, 'What Google said'), h('pre', { class: 'mono', style: 'text-align:left;white-space:pre-wrap' }, f.raw)))); }
      else if (S.reading) list.append(h('div', { class: 'skel', 'aria-label': 'Reading' }, S.slowSince && Date.now() - S.slowSince > 2500 ? h('div', { class: 'muted', style: 'display:flex;gap:12px;align-items:center' }, `Google has not answered for ${Math.round((Date.now() - S.slowSince) / 1000)} s. Still waiting.`, h('button', { class: 'btn', onclick: () => { S.run++; S.reading = false; S.matched = []; S.fail = null; S.stopped = true; renderAll(); } }, 'Stop')) : null, [72, 54, 88, 61, 79, 46, 83, 66, 58, 91, 49, 74].map((w) => h('i', { style: `width:${w}%` }))));
      else if (S.stopped) { S.stopped = false; list.append(h('div', { class: 'state' }, h('h3', {}, 'Stopped before Google answered'), h('p', {}, 'Nothing was read, so this says nothing about what is in the logs.'), h('div', { class: 'acts' }, h('button', { class: 'btn', onclick: () => run({ quiet: true }) }, 'Read again')))); }
      else { const lastChip = topParts().slice(-1)[0]; const wider = S.range.kind === 'last' ? RANGES.find((m) => m > S.range.minutes) : 1440;
        list.append(h('div', { class: 'state' }, h('h3', {}, S.query ? `No lines match in ${inWords()}` : `No lines in ${inWords()}`), h('p', {}, `All of that time was searched${S.live ? ', and new lines will show here' : ''}.`), h('div', { class: 'acts' }, wider && h('button', { class: 'btn', id: 'wider', onclick: () => setRange({ kind: 'last', minutes: wider }) }, 'Search the last ' + rangeWord(wider)), lastChip && topParts().length > 1 && h('button', { class: 'btn', onclick: () => { const l = topParts(); l.pop(); setQuery(partsText(l)); } }, ['Remove ', h('span', { class: 'mono' }, LQL.text(lastChip).slice(0, 40))]), S.query && h('button', { class: 'btn', onclick: () => { S.textMode = false; setQuery(''); } }, 'Clear the search')))); }
      return;
    }
    space.style.height = topOf(S.read) + 'px';
    const H = rowH();
    const a = Math.max(0, indexAt(list.scrollTop) - 8), z = Math.min(S.read, indexAt(list.scrollTop + list.clientHeight) + 12);
    const kids = [];
    for (let i = a; i < z; i++) { kids.push(rowEl(i)); if (S.layout === 'B' && S.expanded.includes(i)) kids.push(h('div', { class: 'inline', style: `top:${topOf(i) + H}px;height:${INLINE}px`, 'data-inline': i }, P.detail(entries[S.matched[i]], { inline: true, row: i }))); }
    // keep an open inline view alive while scrolling, so its own scroll position stays
    const keepers = new Map(); space.querySelectorAll('.inline').forEach((el) => keepers.set(el.dataset.inline + ':' + el.dataset.key, el));
    kids.forEach((k) => { if (k.dataset.inline) k.dataset.key = S.run + ':' + P.detailKey; });
    space.replaceChildren(...kids.map((k) => (k.dataset.inline && keepers.get(k.dataset.inline + ':' + k.dataset.key)) || k));
    space.querySelectorAll('.inline').forEach((el) => { el.style.top = topOf(+el.dataset.inline) + H + 'px'; });
    if (S.pendingNew && list.scrollTop > 4) list.append(h('button', { class: 'btn newpill', style: `position:sticky;top:8px;margin-left:calc(50% - 70px)`, onclick: () => { list.scrollTop = 0; S.pendingNew = 0; renderList(); } }, icon('up'), count(S.pendingNew, 'new line')));
  }
  let raf = 0;
  function onScroll() {
    const list = $('.list');
    if (list.scrollTop < 4) S.pendingNew = 0;
    if (!raf) raf = requestAnimationFrame(() => { raf = 0; renderList(); });
    if (list.scrollTop + list.clientHeight > list.scrollHeight - 600) readOlder();
  }
  function renderFoot() {
    const foot = $('.foot'); if (!foot) return;
    let left;
    if (S.fail && !S.read) left = 'No lines read';
    else if (S.reading) left = [h('span', { class: 'spin' }), S.read ? `Reading… ${count(S.read, 'line')} so far, back to ${clock(coverage())}` : 'Reading…'];
    else if (S.live) left = `${count(S.read, 'line')} · new lines come in at the top`;
    else if (complete()) left = `${count(S.read, 'line')}${S.query ? ' match' + (S.read === 1 ? 'es' : '') : ''} in ${inWords()}`;
    else left = [`At least ${count(S.read, 'line')} · read back to ${clock(coverage())}`, !S.fail && h('button', { class: 'btn', id: 'older', onclick: readOlder }, 'Read older lines')];
    foot.replaceChildren(h('span', { role: 'status', id: 'count', style: 'display:flex;gap:12px;align-items:center' }, left), h('span', { class: 'r' }, S.live ? 'Live' : 'Read ' + ago(Date.now() - S.readAt), ' ', h('button', { class: 'iconbtn', style: 'display:inline-grid;vertical-align:middle', title: 'Read again (⌘R)', 'aria-label': 'Read again', onclick: () => run({ quiet: true, keep: true }) }, icon('refresh'))));
  }
  function renderPanel() {
    const panel = $('.panel');
    $('.app').classList.toggle('haspanel', S.layout !== 'B' && !!S.sel);
    if (S.layout === 'B' || !S.sel) { panel.hidden = true; panel.replaceChildren(); return; }
    panel.hidden = false;
    panel.replaceChildren(P.detail(S.sel, {}));
  }
  function renderResults() { const t = terms(); highlight = t.length ? new RegExp(t.map((x) => x.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')).join('|'), 'gi') : null; renderHead(); renderChart(); renderNotice(); renderFacets(); renderList(); renderFoot(); }
  function renderAll() { renderBar(); renderResults(); renderPanel(); }

  // ---- choosing a line -----------------------------------------------------------------------------------
  const rowOf = (e) => { if (!e) return -1; for (let i = 0; i < S.read; i++) if (entries[S.matched[i]] === e) return i; return -1; };
  function select(e, opts) {
    S.sel = e; if (!(opts && opts.keepTab)) { if (S.tab === 'request' && !(e && e.trace)) S.tab = 'fields'; }
    renderList(); renderPanel();
    const i = rowOf(e);
    if (i >= 0) { const list = $('.list'), y = topOf(i), H = rowH(); if (y < list.scrollTop) list.scrollTop = y; else if (y + H > list.scrollTop + list.clientHeight) list.scrollTop = y + H - list.clientHeight; }
  }
  function toggleInline(i) { const at = S.expanded.indexOf(i); if (at >= 0) S.expanded.splice(at, 1); else { S.expanded.push(i); S.expanded.sort((a, b) => a - b); } renderList(); }
  function listKey(ev) {
    if (ev.target !== ev.currentTarget) return;
    const i = rowOf(S.sel);
    const move = (d) => { ev.preventDefault(); const n = Math.min(S.read - 1, Math.max(0, i < 0 ? 0 : i + d)); if (S.read) select(entries[S.matched[n]]); };
    if (ev.key === 'ArrowDown' || ev.key === 'j') move(1);
    else if (ev.key === 'ArrowUp' || ev.key === 'k') move(-1);
    else if (ev.key === 'PageDown') move(15); else if (ev.key === 'PageUp') move(-15);
    else if (ev.key === 'Home') { ev.preventDefault(); S.read && select(entries[S.matched[0]]); }
    else if ((ev.key === 'Enter' || ev.key === ' ') && i >= 0 && S.layout === 'B') { ev.preventDefault(); toggleInline(i); }
    else if (ev.key === 'Escape' && S.sel) { S.sel = null; renderList(); renderPanel(); }
    else if ((ev.metaKey || ev.ctrlKey) && ev.key === 'c' && S.sel && !String(getSelection())) { ev.preventDefault(); P.copy(P.lineText(S.sel), 'Copied the line'); }
  }
  document.addEventListener('click', (ev) => {
    const row = ev.target.closest('.list .row'); if (!row) return;
    const i = +row.dataset.i, e = entries[S.matched[i]];
    $('.list').focus({ preventScroll: true });
    if (S.layout === 'B') { S.sel = e; toggleInline(i); return; }
    select(S.sel === e ? null : e);
  });
  document.addEventListener('contextmenu', (ev) => { const row = ev.target.closest('.list .row'); if (!row) return; ev.preventDefault(); const e = entries[S.matched[+row.dataset.i]]; if (S.layout !== 'B') select(e); P.rowMenu(e, ev.clientX, ev.clientY); });
  document.addEventListener('keydown', (ev) => {
    const typing = /INPUT|TEXTAREA|SELECT/.test(document.activeElement.tagName);
    if (ev.key === 'Escape') { if ($('.veil')) { $('.veil').remove(); return; } if ($('.menu')) { $('.menu').remove(); return; } if (S.openPop && S.openPop !== 'bar') { closePop(); return; } }
    if (typing || $('.veil')) return;
    if (ev.key === '/' || ((ev.metaKey || ev.ctrlKey) && ev.key === 'f')) { ev.preventDefault(); $('.bar .entry').focus(); }
    else if (ev.key === 'l' && !ev.metaKey) toggleLive();
    else if (ev.key === 'e' && !ev.metaKey) replaceCond(isSev, currentSev() === 'ERROR' ? '' : 'severity>=ERROR');
    else if (ev.key === '?') P.keysDialog();
    else if ((ev.metaKey || ev.ctrlKey) && ev.key === 'r') { ev.preventDefault(); run({ quiet: true, keep: true }); }
    else if ((ev.metaKey || ev.ctrlKey) && ev.key === 'e') { ev.preventDefault(); P.exportDialog(); }
    else if (document.activeElement === document.body && /^(ArrowDown|ArrowUp|j|k)$/.test(ev.key)) { $('.list').focus(); listKey(Object.assign(ev, {})); }
  });

  // ---- live ---------------------------------------------------------------------------------------------
  let liveTimer = 0;
  function toggleLive() { S.live ? stopLive(true) : startLive(); }
  function startLive() {
    if (S.sim !== 'normal') { P.toast('Switch "Pretend" back to "All works" to try the live view.'); return; }
    S.live = true; S.range = { kind: 'last', minutes: 15 }; run({ quiet: true, keep: true });
    liveTimer = setInterval(() => {
      S.now += 1300;
      const made = LOGS.live(S.now);
      let last = entries[entries.length - 1]._t, added = 0;
      for (const e of made) { e._t = last = Math.max(last, Math.min(e._t, S.now)); entries.push(e); if (S.pred(e)) { S.matched.unshift(entries.length - 1); if (S.read < S.matched.length - 1 || true) S.read++; added++; } }
      S.from = S.now - 15 * 60000; S.to = S.now; S.readAt = Date.now();
      if (!added) { renderChart(); return; }
      S.expanded = S.expanded.map((x) => x + added);
      const list = $('.list'); const away = list.scrollTop > 4;
      S.fresh = away ? 0 : added;
      if (away) { S.pendingNew += added; list.scrollTop += added * rowH(); }
      renderResults(); S.fresh = 0;
    }, 1300);
  }
  function stopLive(rerun) { clearInterval(liveTimer); if (!S.live) return; S.live = false; S.range = { kind: 'abs', from: S.from, to: S.to, back: { kind: 'last', minutes: 60 } }; if (rerun) { renderBar(); renderFoot(); } }

  // ---- the strip of the prototype -------------------------------------------------------------------------
  function strip() {
    const seg = (key, options, after) => options.map(([v, label, title]) => h('button', { class: S[key] === v ? 'on' : '', title: title || '', 'data-proto': key + '-' + v, onclick: () => { S[key] = v; after && after(v); strip(); } }, label));
    $('.proto').replaceChildren(
      h('b', {}, 'Prototype'),
      h('div', { class: 'group' }, 'Layout', seg('layout', [['A', 'A  Filters at the side'], ['B', 'B  Like Google'], ['C', 'C  Lines first']], () => { S.textMode = false; S.expanded = []; closePop(); build(); })),
      h('div', { class: 'group' }, 'Look', seg('theme', [['dark', 'Dark'], ['light', 'Light']], () => { $('.app').dataset.theme = S.theme; })),
      h('div', { class: 'group' }, 'Window', seg('width', [['full', 'Full'], ['1440', '1440'], ['1000', '1000']], () => { build(); })),
      h('div', { class: 'group' }, 'Pretend', seg('sim', [['normal', 'All works'], ['slow', 'Slow'], ['google', 'Only a part'], ['rate', 'Too many reads'], ['denied', 'No permission'], ['offline', 'Offline'], ['login', 'Login expired']], (v) => { if (S.live) stopLive(); if (v === 'normal' || v === 'slow' || v === 'google' || v === 'rate') run({ quiet: true, keep: true }); else { S.fail = v; clearTimeout(S.timer); S.reading = false; renderAll(); } })),
      h('span', { class: 'note' }, 'Invented data: 100,000 lines of one day, with an outage 27 to 13 minutes ago.'));
  }

  const P = window.P = window.P || {};
  Object.assign(P, { h, icon, $, S, count, nf, clock, day, ago, sevEl, sevWord, logId, fieldName, fieldCond, sourceCond, addCond, setQuery, setRange, zoom, select, renderResults, renderList, renderPanel, renderAll, run, complete, coverage, inWords, rangeLabel, zone, FIELDS, marked: (t) => marked(t), toggleInline, closePop, isSource, replaceCond });
  window.addEventListener('DOMContentLoaded', () => { strip(); build(); run({ quiet: true }); setInterval(() => { if (!S.reading) renderFoot(); if (S.fail && S.read) renderNotice(); }, 15000); });
})();
