// Every card: what it is, when to use it, a small picture, and an example from the data on screen.
const CARDS = {
  request: { name:'This request', one:'Every log line written while your program answered this one request.',
    when:'You found an error and want to see what happened before it, inside the same request.',
    pic:['req',[[8,'Request came in'],[22,'Cart read'],[41,'Payment asked'],[86,'Gave up']]],
    example:'6 lines in 240 ms. This one is 4th, and the only error.' },
  time: { name:'Same time', one:'Lines from every source written in the seconds around this one, whichever request they belong to.',
    when:'The request alone does not explain it. Something else, such as a database, may have been slow then.',
    pic:['time',[[12,'payments'],[30,'database'],[50,'this line'],[72,'checkout']]],
    example:'31 lines from 3 sources in the 10 seconds around 13:02:07.' },
  principal: { name:'Principal', one:'Who did something: a person, or a program with its own account.',
    when:'You want to know who changed a setting or read a secret.',
    pic:['who',['Person','Program','Google']],
    example:'ci-deployer@northwind-prod-4481, a program. It made 12 changes today.' },
  severity: { name:'Severity', one:'How serious the program said a line is, from Debug to Emergency.',
    when:'Start with “Errors and worse” to see only what failed.',
    pic:['sev',['Debug','Info','Warning','Error','Critical']],
    example:'This line is Error. In the last hour: 36 errors, 0 critical.' },
};
const RENAMES = [['Around it','Same time','Done in this mock-up'],['Trace','Across services','Your call'],['Labels','Tags added by the program','Your call'],['Insert ID','Line’s own number','Your call'],['Resource','Where it ran','Your call']];
function picture([kind, data]) {
  if (kind === 'sev') return `<div class="pic steps">${data.map((s,i) => `<span style="height:${10+i*9}px" class="${s==='Error'?'hot':''}"></span><em>${s}</em>`).join('')}</div>`;
  if (kind === 'who') return `<div class="pic who">${data.map(s => `<span class="${s==='Program'?'hot':''}">${s}</span>`).join('')}<small>does something</small></div>`;
  return `<div class="pic line">${kind==='req' ? '<span class="span"></span>' : '<span class="window"></span>'}${data.map(([x,l],i) => `<i style="left:${x}%" class="${l==='Gave up'||l==='this line'?'hot':''}"></i><em style="left:${x}%;top:${i%2?44:6}px">${l}</em>`).join('')}</div>`;
}
const card = (k, show) => { const c = CARDS[k]; return `<h2>${c.name}</h2><p>${c.one}</p>${picture(c.pic)}<p class="muted">${c.when}</p><p class="yours"><span class="small quiet">In your data</span><br>${c.example}</p>${show ? `<button class="btn" data-show="${k}">Show me</button>` : ''}`; };
const { app, main } = shell({ page:'cards', tool:'log',
  controls:'<span class="group"><button id="first">Show as a first visit</button></span><span class="group"><b>Press ?</b> then click anything</span>' });
let view = 'line', tab = 'request', strip = !localStorage.getItem('proto-strip'), what = false, find = '';
const LINES = [['13:02:06.920','Info','POST /checkout came in'],['13:02:06.955','Info','cart read, 3 items'],['13:02:06.980','Info','asking paywell to charge 42.00 EUR'],['13:02:07.160','Error','DeadlineExceeded: the payment provider did not answer in 10 s'],['13:02:07.161','Warning','order ord_77120 left unpaid'],['13:02:07.162','Info','answered 504']];
const q_ = k => `<button class="q" data-card="${k}" aria-label="What is ${CARDS[k].name}?">${icon('help')}</button>`;
function draw() {
  app.classList.toggle('what', what);
  if (view === 'guide') {
    const hit = Object.keys(CARDS).filter(k => JSON.stringify(CARDS[k]).toLowerCase().includes(find.toLowerCase()));
    main.innerHTML = `<div class="toolbar"><button class="btn plain" data-view="line">${icon('back')} Logs</button><h2>Guide</h2><input class="field" id="find" placeholder="Search the guide" style="width:260px" value="${find}"></div>
      <div class="body"><div class="guide" id="cards">${hit.map(k => `<article>${card(k,true)}</article>`).join('') || '<p class="muted">Nothing matches.</p>'}</div>
      <div class="names"><h2>Names that may be unclear</h2><table><tr><th>Now</th><th>Could be</th><th></th></tr>${RENAMES.map(r => `<tr>${r.map(v => `<td>${v}</td>`).join('')}</tr>`).join('')}</table></div></div>`;
    return;
  }
  const rows = LINES.map((l,i) => `<tr class="${i===3?'on':''}"><td class="num" style="width:140px">${l[0]}</td><td style="width:130px" class="${l[1]==='Error'?'bad':''}">${l[1]}</td><td class="mono">${l[2]}</td></tr>`).join('');
  main.innerHTML = `<div class="toolbar"><span class="chip">Errors and worse</span><span class="grow"></span><button class="btn plain" data-view="guide">${icon('help')} Guide</button><button class="btn plain" id="whatbtn">What is this? <kbd>?</kbd></button></div>
    <div class="split"><div class="body"><table><thead><tr><th style="width:140px">Time</th><th style="width:130px" data-what="severity">Severity ${q_('severity')}</th><th>Message</th></tr></thead><tbody>${rows}</tbody></table></div>
    <aside class="side"><div class="side-head"><b class="bad">Error</b><span class="quiet">13:02:07.160, checkout-api</span></div>
      <div class="tabs">${[['fields','Fields'],['request','This request'],['time','Same time']].map(([k,n]) => `<span data-what="${CARDS[k]?k:''}"><button data-tab="${k}" class="${tab===k?'on':''}">${n}</button>${CARDS[k]?q_(k):''}</span>`).join('')}</div>
      ${strip && CARDS[tab] ? `<div class="strip"><span>${CARDS[tab].one}</span><button class="btn plain" id="ok" aria-label="Dismiss">${icon('x')}</button></div>` : ''}
      <div class="side-body">${tab==='fields' ? [['Severity','Error','severity'],['Principal','ci-deployer@northwind-prod-4481','principal'],['Source','checkout-api','']].map(([n,v,k]) => `<div class="fact" data-what="${k}"><span class="quiet">${n} ${k?q_(k):''}</span><span>${v}</span></div>`).join('')
        : (tab==='request' ? LINES : LINES.slice(2,5).concat([['13:02:07.170','Warning','database: slow commit, 1.9 s']])).map(l => `<div class="mini ${l[0]==='13:02:07.160'?'on':''}"><span class="quiet num">${l[0].slice(3)}</span><span>${l[2]}</span></div>`).join('')}</div></aside></div>
    <div class="status"><span>${what ? 'Click anything with a dotted line to read about it. Escape leaves.' : '36 lines in the last hour'}</span></div>`;
}
function openCard(k, at) {
  $('.pop')?.remove();
  const p = document.createElement('div'); p.className = 'pop card'; p.tabIndex = -1; p.innerHTML = card(k); app.append(p);
  const a = app.getBoundingClientRect(), r = at.getBoundingClientRect();
  p.style.left = Math.max(8, Math.min(r.left - a.left - 40, a.width - p.offsetWidth - 8)) + 'px';
  p.style.top = Math.max(56, Math.min(r.bottom - a.top + 6, a.height - p.offsetHeight - 8)) + 'px';
  p.focus();
}
app.addEventListener('click', e => {
  if (what) { const w = e.target.closest('[data-what]:not([data-what=""])'); if (w) { e.stopPropagation(); return openCard(w.dataset.what, w); } }
  if (e.target.closest('.pop')) return;
  $('.pop')?.remove();
  const t = e.target.closest('button'); if (!t) return;
  if (t.dataset.card) return openCard(t.dataset.card, t);
  if (t.dataset.tab) tab = t.dataset.tab;
  if (t.dataset.view) view = t.dataset.view;
  if (t.dataset.show) { view = 'line'; const k = t.dataset.show; tab = k === 'principal' || k === 'severity' ? 'fields' : k; draw(); const el = $(`[data-what="${k}"]`); el.classList.add('flash'); return; }
  if (t.id === 'ok') { strip = false; localStorage.setItem('proto-strip', 1); }
  if (t.id === 'whatbtn') what = !what;
  draw();
});
app.addEventListener('input', e => { if (e.target.id !== 'find') return; find = e.target.value; draw(); const f = $('#find'); f.focus(); f.setSelectionRange(find.length, find.length); });
document.addEventListener('keydown', e => {
  if (e.target.tagName === 'INPUT') return;
  if (e.key === '?') { what = !what; view = 'line'; $('.pop')?.remove(); draw(); }
  if (e.key === 'Escape') { if ($('.pop')) $('.pop').remove(); else { what = false; draw(); } }
});
$('#first').onclick = () => { localStorage.removeItem('proto-strip'); strip = true; view = 'line'; tab = 'request'; draw(); };
document.head.insertAdjacentHTML('beforeend', `<style>
.chip { border:1px solid var(--line-control); border-radius:var(--radius); padding:3px 10px; }
.bad { color:var(--danger); }
.q { border:0; background:none; padding:0 2px; color:var(--quiet); vertical-align:-3px; border-radius:50%; } .q:hover { color:var(--text); }
.tabs { display:flex; gap:var(--md); padding:0 var(--md); border-bottom:1px solid var(--line); height:38px; flex:none; }
.tabs span { display:flex; align-items:center; gap:2px; }
.tabs button[data-tab] { border:0; background:none; height:38px; padding:0; color:var(--muted); border-bottom:2px solid transparent; border-top:2px solid transparent; }
.tabs button[data-tab].on { color:var(--text); font-weight:500; border-bottom-color:var(--text); }
.strip { display:flex; gap:var(--sm); align-items:flex-start; padding:var(--sm) var(--md); border-bottom:1px solid var(--line); background:var(--hover); }
.fact { display:flex; justify-content:space-between; gap:var(--md); padding:var(--sm) 0; border-bottom:1px solid var(--line); overflow-wrap:anywhere; }
.mini { display:flex; gap:var(--md); padding:var(--xs) var(--sm); border-radius:var(--radius); } .mini.on { background:var(--selected); }
.card { width:340px; outline:none; padding:var(--lg); max-height:calc(100% - 64px); overflow:auto; } .card p, .guide p { margin:var(--sm) 0; }
.yours { border-top:1px solid var(--line); padding-top:var(--sm); }
.pic { position:relative; margin:var(--md) var(--xl); font-style:normal; } .pic em { font-style:normal; font-size:11px; line-height:14px; color:var(--quiet); }
.pic.line { height:62px; } .pic.line:before { content:""; position:absolute; left:0; right:0; top:31px; border-top:1px solid var(--line-control); }
.pic.line i { position:absolute; top:27px; width:9px; height:9px; margin-left:-4px; border-radius:50%; background:var(--quiet); }
.pic.line em { position:absolute; transform:translateX(-50%); white-space:nowrap; }
.pic.line i.hot { background:var(--danger); }
.pic .span { position:absolute; left:8%; width:78%; top:24px; height:15px; border-radius:8px; background:var(--selected); }
.pic .window { position:absolute; left:26%; width:50%; top:18px; height:27px; border:1px dashed var(--accent); border-radius:6px; }
.pic.steps { margin-left:0; margin-right:0; display:grid; grid-template-columns:repeat(5,1fr); grid-auto-flow:column; grid-template-rows:48px 16px; gap:var(--xs); align-items:end; text-align:center; }
.pic.steps span { background:var(--selected); border-radius:3px; } .pic.steps span.hot { background:var(--danger); }
.pic.who { margin-left:0; display:flex; gap:var(--sm); align-items:center; } .pic.who span { border:1px solid var(--line-control); border-radius:var(--radius); padding:var(--xs) var(--sm); } .pic.who span.hot { border-color:var(--accent); color:var(--accent); } .pic.who small { color:var(--quiet); }
.what [data-what]:not([data-what=""]) { outline:1px dashed var(--accent); outline-offset:-2px; cursor:help; }
.flash { outline:2px solid var(--accent); outline-offset:2px; border-radius:4px; }
.guide { display:grid; grid-template-columns:repeat(auto-fill,minmax(300px,1fr)); gap:var(--lg); padding:var(--xl); }
.guide article { border:1px solid var(--line); border-radius:var(--radius-lg); background:var(--card); padding:var(--lg); }
.names { padding:0 var(--xl) var(--xl); max-width:760px; }
</style>`);
const s = new URLSearchParams(location.search);
if (s.get('view')) view = s.get('view');
draw();
if (s.get('card')) openCard(s.get('card'), $(`[data-card="${s.get('card')}"]`));
