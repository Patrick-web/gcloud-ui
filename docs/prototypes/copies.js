let copies = [
  { id:1, kind:'json', when:'13:02', tool:'Logs', res:'checkout-api', field:'err', pin:true, text:'{"code":"DeadlineExceeded","provider":"paywell","attempt":3,"waited_ms":10000,"order":{"id":"ord_77120","total":{"amount":4200,"currency":"EUR"}}}' },
  { id:2, kind:'csv', when:'12:58', tool:'Logs', res:'checkout-api', field:'3 rows', text:'time,severity,source,message\n13:02:07.160,Error,checkout-api,the payment provider did not answer in 10 s\n13:01:57.160,Error,checkout-api,the payment provider did not answer in 10 s\n13:01:47.160,Error,checkout-api,the payment provider did not answer in 10 s' },
  { id:3, kind:'json', when:'11:40', tool:'Logs', res:'checkout-api', field:'err', text:'{"code":"DeadlineExceeded","provider":"paywell","attempt":1,"waited_ms":10000,"order":{"id":"ord_76004","total":{"amount":1850,"currency":"EUR"}}}' },
  { id:4, kind:'text', when:'10:15', tool:'IAM', res:'ci-deployer', field:'Account', text:'ci-deployer@northwind-prod-4481.iam.gserviceaccount.com' },
  { id:5, kind:'text', when:'Yesterday', tool:'Storage', res:'northwind-invoices', field:'File path', text:'gs://northwind-invoices/2026/12/invoice-run-final.pdf' },
  { id:6, kind:'csv', when:'26 Dec', tool:'Spanner', res:'orders', field:'2 rows', text:'order_id,customer,total,currency\nord_77120,cus_1042,42.00,EUR\nord_76004,cus_0881,18.50,EUR' },
];
const { app, main } = shell({ page:'copies', tool:'copy', copies:copies.length,
  controls:'<span class="group"><button id="none">Show with no copies</button></span>' });
let filter = 'All', find = '', open = null, picked = [];
const json = t => { try { return JSON.stringify(JSON.parse(t), null, 2); } catch { return null; } };
const colour = t => esc(t).replace(/(&quot;(?:[^&]|&(?!quot;))*&quot;)(\s*:)?/g, (m, s, c) => c ? `<span class="k">${s}</span>${c}` : `<span class="s">${s}</span>`);
const preview = c => c.kind === 'csv' ? `<table>${c.text.split('\n').slice(0,3).map((l,i) => `<tr>${l.split(',').slice(0,3).map(v => `<${i?'td':'th'}>${esc(v)}</${i?'td':'th'}>`).join('')}</tr>`).join('')}</table>`
  : c.kind === 'json' ? `<pre class="pre">${colour(json(c.text))}</pre>` : `<pre class="pre">${esc(c.text)}</pre>`;
const source = c => `${c.tool} · northwind-prod-4481 · ${c.res} · ${c.field}`;
function goTo(c) {
  const where = { Logs:'the log line in Logs', IAM:'the account in IAM', Storage:'the file in Storage', Spanner:'the rows in Spanner' }[c.tool];
  toast(`Would open ${where}: ${c.res}, with ${c.field} marked.`);
}
function list() {
  const shown = copies.filter(c => (filter === 'All' || c.tool === filter) && (c.text + source(c)).toLowerCase().includes(find.toLowerCase())).sort((a,b) => !!b.pin - !!a.pin);
  return shown.length ? `<div class="grid">${shown.map(c => `<article class="copy" data-open="${c.id}" tabindex="0">
    <div class="peek">${preview(c)}</div>
    <div class="meta"><div class="src" title="${esc(source(c))}"><b>${c.field}</b> in ${c.res}</div>
      <div class="small quiet">${c.tool}, northwind-prod-4481</div>
      <div class="row"><span class="small quiet">${c.when}${c.pin ? ', pinned' : ', 7 days'}</span><span class="grow"></span>
        <button class="btn plain ${c.pin?'on':''}" data-pin="${c.id}" aria-label="${c.pin?'Unpin':'Pin'}">${icon('pin')}</button>
        <button class="btn plain" data-go="${c.id}">Go to source</button></div></div></article>`).join('')}</div>`
    : `<p class="empty muted">No copy matches.</p>`;
}
function draw() {
  setCopies(copies.length);
  if (!copies.length) { main.innerHTML = `<div class="empty"><h2>No copies yet</h2><p class="muted">What you copy in the app is kept here for 7 days.<br>The icon in the side bar is hidden until then.</p><button class="btn" id="back">Bring the examples back</button></div>`; return; }
  const c = copies.find(x => x.id === open);
  if (c) return editor(c);
  main.innerHTML = `<div class="toolbar"><h2>Copies</h2><input class="field" id="find" placeholder="Search all copies" value="${esc(find)}" style="width:260px">
    <span class="seg">${['All','Logs','IAM','Storage','Spanner'].map(t => `<button data-filter="${t}" class="${t===filter?'on':''}">${t}</button>`).join('')}</span><span class="grow"></span>
    <button class="btn plain" id="clear">Clear all</button></div><div class="body" id="list">${list()}</div>
    <div class="status"><span>${copies.length} copies, kept on this Mac</span><span>Pinned copies never expire</span></div>`;
}
function editor(c) {
  const others = copies.filter(x => x.id !== c.id && x.kind === c.kind);
  const other = copies.find(x => x.id === picked[0]);
  const laid = c.text.includes('\n');
  const diff = (a, b) => { const A = (json(a) || a).split('\n'), B = (json(b) || b).split('\n');
    return `<pre class="pre">${A.map((l,i) => l === B[i] ? esc(l) : `<mark>${esc(l)}</mark>`).join('\n')}</pre>`; };
  main.innerHTML = `<div class="toolbar"><button class="btn plain" id="close">${icon('back')} Copies</button><span class="muted">${esc(source(c))}</span><span class="grow"></span>
    <button class="btn plain" data-go="${c.id}">Go to source</button>
    ${c.kind === 'json' ? '<button class="btn" id="lay">Lay out JSON</button>' : ''}
    ${others.length ? `<select class="field" id="cmp" aria-label="Compare with"><option value="">Compare with…</option>${others.map(x => `<option value="${x.id}" ${other===x?'selected':''}>${x.field} in ${x.res}, ${x.when}</option>`).join('')}</select>` : ''}
    <button class="btn primary" id="again">Copy</button></div>
    <div class="split">${other ? `<div class="pane"><div class="small quiet">This copy, ${c.when}</div>${diff(c.text, other.text)}</div><div class="pane"><div class="small quiet">${other.when}</div>${diff(other.text, c.text)}</div>`
      : `<textarea class="edit" spellcheck="false" aria-label="Copied text">${esc(c.text)}</textarea>`}</div>
    <div class="status"><span>${other ? 'Lines that differ are marked' : laid ? 'Laid out' : 'As copied'}</span><span>Editing and copying keeps a new copy</span></div>`;
}
main.addEventListener('click', e => {
  const t = e.target.closest('button, [data-open]'); if (!t) return;
  const c = copies.find(x => x.id === +(t.dataset.go || t.dataset.pin || t.dataset.open || open));
  if (t.dataset.go) return goTo(c);
  if (t.dataset.pin) { c.pin = !c.pin; return draw(); }
  if (t.dataset.filter) { filter = t.dataset.filter; return draw(); }
  if (t.dataset.open) { open = c.id; picked = []; }
  if (t.id === 'close') open = null;
  if (t.id === 'lay') { $('.edit').value = json($('.edit').value) || $('.edit').value; return; }
  if (t.id === 'again') { const v = $('.edit')?.value ?? c.text; if (v !== c.text) { open = Date.now(); copies.unshift({ ...c, id:open, text:v, when:'Just now', pin:false }); } toast('Copied'); }
  if (t.id === 'clear') { window.kept = copies; copies = []; }
  if (t.id === 'back') copies = window.kept;
  draw();
});
main.addEventListener('input', e => { if (e.target.id === 'find') { find = e.target.value; $('#list').innerHTML = list(); } });
main.addEventListener('change', e => { if (e.target.id === 'cmp') { picked = e.target.value ? [+e.target.value] : []; draw(); } });
main.addEventListener('keydown', e => { if (e.key === 'Enter' && e.target.dataset.open) { open = +e.target.dataset.open; draw(); } });
document.addEventListener('keydown', e => { if (e.key === 'Escape' && open) { open = null; draw(); } });
$('#none').onclick = () => { window.kept = copies.length ? copies : window.kept; copies = []; open = null; draw(); };
document.head.insertAdjacentHTML('beforeend', `<style>
.grid { display:grid; grid-template-columns:repeat(auto-fill,minmax(290px,1fr)); gap:var(--lg); padding:var(--xl); align-content:start; }
.copy { border:1px solid var(--line); border-radius:var(--radius-lg); background:var(--card); overflow:hidden; min-width:0; }
.copy:hover { border-color:var(--line-control); }
.peek { height:118px; overflow:hidden; padding:var(--md); border-bottom:1px solid var(--line); -webkit-mask-image:linear-gradient(#000 70%,transparent); }
.peek .pre { font-size:11.5px; line-height:16px; }
.peek th,.peek td { height:24px; font-size:12px; padding:0 6px; }
.meta { padding:var(--sm) var(--md); }
.src { white-space:nowrap; overflow:hidden; text-overflow:ellipsis; } .src b { font-weight:600; }
.row { display:flex; align-items:center; gap:var(--xs); margin-top:var(--xs); }
.empty { margin:auto; text-align:center; padding:var(--xxl); }
.edit,.pane { flex:1; min-width:0; margin:0; border:0; resize:none; background:var(--card); color:var(--text); font:12.5px/20px var(--mono); padding:var(--lg); overflow:auto; }
.pane + .pane { border-left:1px solid var(--line); } .pane mark { background:var(--mark); color:inherit; }
</style>`);
const q = new URLSearchParams(location.search); if (q.get('open')) { open = +q.get('open'); picked = q.get('cmp') ? [+q.get('cmp')] : []; }
draw();
