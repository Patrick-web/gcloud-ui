const NOW = new Date(2026, 11, 29, 13, 14), DAY = 864e5;
const MONTHS = ['January','February','March','April','May','June','July','August','September','October','November','December'];
const WD = ['Sun','Mon','Tue','Wed','Thu','Fri','Sat'];
const day = (d, n = 0) => new Date(d.getFullYear(), d.getMonth(), d.getDate() + n);
const at = (d, h, m = 0) => new Date(d.getFullYear(), d.getMonth(), d.getDate(), h, m);
const today = day(NOW), monday = d => day(d, -((d.getDay() + 6) % 7));
const { app, main } = shell({ page:'time', tool:'log',
  controls:'<span class="group"><b>Clock</b><button data-clock="24" class="on">24 hour</button><button data-clock="12">12 hour</button></span>',
  note:'Today is Tue 29 Dec 2026, 13:14 in this mock-up.' });
let clock = 24, open = true, from = at(day(today,-4), 14), to = at(day(today,-4), 16), month = new Date(2026, 11), text = '', bad = '', applied = null, anchor = null, drag = false, focus = day(today,-4);
const time = d => clock === 24 ? `${String(d.getHours()).padStart(2,'0')}:${String(d.getMinutes()).padStart(2,'0')}` : `${d.getHours()%12||12}:${String(d.getMinutes()).padStart(2,'0')} ${d.getHours()<12?'am':'pm'}`;
const date = d => `${WD[d.getDay()]} ${d.getDate()} ${MONTHS[d.getMonth()].slice(0,3)}${d.getFullYear()!==2026?' '+d.getFullYear():''}`;
const same = (a,b) => +day(a) === +day(b);
const allDay = () => from.getHours()+from.getMinutes() === 0 && to.getHours() === 23 && to.getMinutes() === 59;
const label = () => allDay() ? (same(from,to) ? `${date(from)}, all day` : `${date(from)} to ${date(to)}`) : same(from,to) ? `${date(from)}, ${time(from)} to ${time(to)}` : `${date(from)} ${time(from)} to ${date(to)} ${time(to)}`;
function length() {
  const m = Math.round((to - from) / 6e4), d = Math.round((day(to) - day(from)) / DAY) + 1;
  if (allDay()) return d === 1 ? '1 day' : `${d} days`;
  return m < 60 ? `${m} minutes` : m < 2880 ? `${+(m/60).toFixed(1)} hours` : `${Math.round(m/1440)} days`;
}
const whole = (a, b) => [at(a,0), at(b,23,59)];
const RANGES = { 'Today':() => whole(today,today), 'Yesterday':() => whole(day(today,-1),day(today,-1)), 'This week':() => whole(monday(today),today),
  'Last week':() => whole(day(monday(today),-7),day(monday(today),-1)), 'This month':() => whole(new Date(2026,11,1),today), 'Last month':() => whole(new Date(2026,10,1),new Date(2026,10,30)) };
const RECENT = { 'Last 15 minutes':15, 'Last hour':60, 'Last 6 hours':360 };
// Typed text: a few of the planned phrases.
const clockOf = s => { const m = s.match(/^(\d{1,2})(?::(\d\d))?\s*(am|pm)?$/); if (!m || +m[1] > 23) return null; let h = +m[1]; if (m[3]) h = h % 12 + (m[3] === 'pm' ? 12 : 0); return [h, +(m[2]||0)]; };
function parse(raw) {
  const s = raw.trim().toLowerCase().replace(/\s+/g,' '); let m;
  const back = min => [new Date(NOW - min * 6e4), NOW];
  if ((m = s.match(/^(?:last )?(\d+) ?(m|min|minutes?|h|hours?|d|days?)$/))) return back(+m[1] * (m[2][0]==='m'?1:m[2][0]==='h'?60:1440));
  for (const k in RANGES) if (s === k.toLowerCase()) return RANGES[k]();
  if ((m = s.match(/^since yesterday (.+)$/)) && clockOf(m[1])) return [at(day(today,-1), ...clockOf(m[1])), NOW];
  if ((m = s.match(/^between (.+) and (.+) yesterday$/)) && clockOf(m[1]) && clockOf(m[2])) return [at(day(today,-1), ...clockOf(m[1])), at(day(today,-1), ...clockOf(m[2]))];
  if ((m = s.match(/^(yesterday|today|last (sun|mon|tue|wed|thu|fri|sat)\w*)(?: (.+?) to (.+))?$/))) {
    let d = m[1]==='today' ? today : day(today,-1);
    if (m[2]) { const w = WD.findIndex(x => x.toLowerCase() === m[2]); d = day(today, -(((today.getDay() - w + 7) % 7) || 7)); }
    if (!m[3]) return whole(d,d);
    const a = clockOf(m[3]), b = clockOf(m[4]); if (a && b) return [at(d,...a), at(d,...b)];
  }
  if ((m = s.match(/^around (.+)$/)) && clockOf(m[1])) { const c = at(today, ...clockOf(m[1])); return [new Date(+c - 9e5), new Date(+c + 9e5)]; }
  return null;
}
function calendar() {
  const first = monday(month);
  return Array.from({ length:42 }, (_, i) => { const d = day(first, i), inR = d >= day(from) && d <= day(to), edge = same(d,from) || same(d,to), old = d < day(today,-30), later = d > today;
    return `<button class="d ${d.getMonth()!==month.getMonth()?'other':''} ${inR?'in':''} ${edge?'edge':''} ${same(d,today)?'now':''} ${old?'old':''}" data-day="${+d}" tabindex="${same(d,focus)?0:-1}" ${later?'disabled':''} aria-label="${date(d)}">${d.getDate()}</button>`; }).join('');
}
function card() {
  return `<div class="pop picker" role="dialog" aria-label="Choose a time">
    <div class="typed"><input class="field" id="type" placeholder="Type it: “last friday 2pm to 4pm”" value="${esc(text)}" autocomplete="off"><span class="says ${bad?'bad':''}">${bad || label()}</span></div>
    <div class="mid"><div class="ranges">${Object.keys(RANGES).map(k => `<button data-range="${k}">${k}</button>`).join('')}<span class="small quiet">Recent</span>${Object.keys(RECENT).map(k => `<button data-recent="${k}">${k}</button>`).join('')}</div>
      <div class="cal"><div class="mhead"><button class="btn plain" data-month="-1" aria-label="Month before">${icon('left')}</button><button class="btn plain" id="whole" title="Choose the whole month">${MONTHS[month.getMonth()]} ${month.getFullYear()}</button><button class="btn plain" data-month="1" aria-label="Month after" ${month >= new Date(2026,11) ? 'disabled' : ''}>${icon('chev')}</button></div>
        <div class="grid7">${['Mo','Tu','We','Th','Fr','Sa','Su'].map(d => `<span class="small quiet">${d}</span>`).join('')}${calendar()}</div></div></div>
    <div class="times"><label>From <b>${date(from)}</b><input class="field t" id="tf" value="${time(from)}" aria-label="Start time"></label><label>To <b>${date(to)}</b><input class="field t" id="tt" value="${time(to)}" aria-label="End time"></label><label><input type="checkbox" id="all" ${allDay()?'checked':''}> All day</label></div>
    <div class="quick">${[['Morning',6,12],['Afternoon',12,18],['Working hours',9,17],['Night',0,6]].map(([n,a,b]) => `<button class="btn plain" data-part="${a}-${b}">${n}</button>`).join('')}</div>
    ${day(from) < day(today,-30) ? '<div class="oldnote">Log lines older than about 30 days may be gone.</div>' : ''}
    <div class="end"><span class="muted">${length()}</span><span class="grow"></span><button class="btn" id="cancel">Cancel</button><button class="btn primary" id="show">Show time</button></div></div>`;
}
function draw(keep) {
  const el = keep && document.activeElement, id = el?.id, pos = el?.selectionStart;
  main.innerHTML = `<div class="toolbar"><span class="chip">Errors and worse</span><span class="seg">${['5 min','15 min','1 hour','6 hours','1 day','7 days'].map(x => `<button class="${!applied && x==='1 hour'?'on':''}">${x}</button>`).join('')}</span>
    <button class="btn ${applied||open?'on':''}" id="other">${applied || 'Other time'} ${icon('down')}</button></div><div class="body rest">${applied ? `Showing ${applied}` : '36 lines in the last hour'}</div>${open ? card() : ''}`;
  if (id) { const n = $('#'+id); n?.focus(); if (n?.type === 'text') n.setSelectionRange(pos, pos); }
}
const set = (a, b) => { from = a <= b ? a : b; to = a <= b ? b : a; month = new Date(from.getFullYear(), from.getMonth()); focus = day(from); bad = ''; };
function pick(d) { if (anchor) { set(at(d < anchor ? d : anchor, 0), at(d < anchor ? anchor : d, 23, 59)); anchor = null; } else { anchor = d; set(at(d,0), at(d,23,59)); } text = ''; }
main.addEventListener('pointerdown', e => { const b = e.target.closest('[data-day]:not([disabled])'); if (!b) return; e.preventDefault(); const d = new Date(+b.dataset.day); drag = true; pick(d); draw(); });
main.addEventListener('pointerover', e => { const b = e.target.closest('[data-day]:not([disabled])'); if (!drag || !anchor || !b) return; const d = new Date(+b.dataset.day); if (!same(d, anchor) || !same(from, to)) { set(at(d < anchor ? d : anchor, 0), at(d < anchor ? anchor : d, 23, 59)); draw(); } });
addEventListener('pointerup', () => { if (drag && anchor && !same(from,to)) anchor = null; drag = false; });
main.addEventListener('click', e => {
  const t = e.target.closest('button'); if (!t) return;
  if (t.dataset.day) { if (e.detail === 0) { pick(new Date(+t.dataset.day)); draw(); $('.d[tabindex="0"]').focus(); } return; }
  anchor = null;
  if (t.id === 'other') open = !open;
  if (t.id === 'cancel') open = false;
  if (t.id === 'show') { applied = label(); open = false; }
  if (t.dataset.range) { set(...RANGES[t.dataset.range]()); text = ''; }
  if (t.dataset.recent) { set(new Date(NOW - RECENT[t.dataset.recent] * 6e4), NOW); text = ''; }
  if (t.dataset.month) month = new Date(month.getFullYear(), month.getMonth() + +t.dataset.month);
  if (t.id === 'whole') { const last = new Date(month.getFullYear(), month.getMonth()+1, 0); set(at(month,0), at(last > today ? today : last, 23, 59)); text = ''; }
  if (t.dataset.part) { const [a,b] = t.dataset.part.split('-'); set(at(from,+a), at(to,+b)); text = ''; }
  draw();
});
main.addEventListener('input', e => {
  if (e.target.id !== 'type') return;
  text = e.target.value; const r = text && parse(text);
  if (r) set(...r); else bad = text ? 'Not understood yet. Try “yesterday” or “30 min”' : '';
  draw(true);
});
main.addEventListener('change', e => {
  if (e.target.id === 'all') { e.target.checked ? set(...whole(from,to)) : set(at(from,9), at(to,17)); draw(); }
  if (e.target.classList.contains('t')) { const c = clockOf(e.target.value.trim().toLowerCase()), isFrom = e.target.id === 'tf'; if (c) set(isFrom ? at(from,...c) : from, isFrom ? to : at(to,...c)); draw(); if (!c) toast('Type a time such as 14:00 or 2pm'); }
});
document.addEventListener('keydown', e => {
  if (!open) return;
  if (e.key === 'Escape') { open = false; return draw(); }
  if (e.target.id === 'type' && e.key === 'Enter' && !bad) { applied = label(); open = false; return draw(); }
  if (e.target.classList.contains('t') && (e.key === 'ArrowUp' || e.key === 'ArrowDown')) { e.preventDefault(); const step = (e.key === 'ArrowUp' ? 15 : -15) * 6e4, isFrom = e.target.id === 'tf'; isFrom ? set(new Date(+from + step), to) : set(from, new Date(+to + step)); return draw(true); }
  const move = { ArrowLeft:-1, ArrowRight:1, ArrowUp:-7, ArrowDown:7 }[e.key];
  if (move && e.target.dataset.day) { e.preventDefault(); const n = day(focus, move); if (n <= today) { focus = n; month = new Date(n.getFullYear(), n.getMonth()); draw(); $('.d[tabindex="0"]').focus(); } }
});
$('.proto').addEventListener('click', e => { const c = e.target.dataset.clock; if (!c) return; clock = +c; $$('[data-clock]').forEach(b => b.classList.toggle('on', b.dataset.clock === c)); draw(); });
document.head.insertAdjacentHTML('beforeend', `<style>
.chip { border:1px solid var(--line-control); border-radius:var(--radius); padding:3px 10px; }
.rest { padding:var(--xl); color:var(--quiet); }
.picker { left:min(330px, calc(100% - 640px)); top:100px; width:600px; max-height:calc(100% - 108px); overflow:auto; }
.typed { padding:var(--md); border-bottom:1px solid var(--line); } .typed .field { width:100%; height:36px; }
.says { display:block; margin-top:var(--sm); font-weight:500; } .says.bad { font-weight:400; color:var(--warning); }
.mid { display:flex; border-bottom:1px solid var(--line); }
.ranges { width:170px; flex:none; border-right:1px solid var(--line); padding:var(--sm); display:flex; flex-direction:column; }
.ranges button { border:0; background:none; text-align:left; height:var(--h-side-row); padding:0 var(--sm); border-radius:6px; flex:none; } .ranges button:hover { background:var(--hover); }
.ranges span { padding:var(--sm) var(--sm) 0; }
.cal { flex:1; padding:var(--sm) var(--md) var(--md); }
.mhead { display:flex; justify-content:space-between; margin-bottom:var(--xs); } #whole { font-weight:500; color:var(--text); }
.grid7 { display:grid; grid-template-columns:repeat(7,1fr); row-gap:2px; text-align:center; touch-action:none; }
.d { border:0; background:none; height:32px; font-variant-numeric:tabular-nums; user-select:none; }
.d:hover:not([disabled]):not(.edge) { background:var(--hover); } .d.other, .d.old { color:var(--quiet); } .d[disabled] { opacity:.35; }
.d.now { text-decoration:underline; text-underline-offset:4px; }
.d.in { background:var(--selected); color:var(--text); } .d.edge { background:var(--accent-fill); color:#fff; border-radius:6px; }
.app[data-theme="dark"] .d.edge { color:#fff; }
.times { display:flex; flex-wrap:wrap; gap:var(--md) var(--lg); align-items:center; padding:var(--md) var(--md) 0; } .times label { display:flex; gap:var(--sm); align-items:center; white-space:nowrap; } .times b { font-weight:500; } .t { width:86px; text-align:center; font-variant-numeric:tabular-nums; }
.quick { padding:var(--xs) var(--sm) var(--sm); }
.oldnote { padding:0 var(--md) var(--sm); color:var(--warning); }
.end { display:flex; gap:var(--sm); align-items:center; padding:var(--md); border-top:1px solid var(--line); }
</style>`);
const s = new URLSearchParams(location.search);
if (s.get('say')) { text = s.get('say'); const r = parse(text); if (r) set(...r); }
draw();
