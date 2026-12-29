const ME = 'you@northwind.example';
const GAPS = [
  { what:'Folder “payments”', id:'folders/418800112233', perm:'resourcemanager.folders.getIamPolicy' },
  { what:'Folder “commerce”', id:'folders/418800445566', perm:'resourcemanager.folders.getIamPolicy' },
  { what:'Folder “northwind-teams”', id:'folders/418800778899', perm:'resourcemanager.folders.getIamPolicy' },
  { what:'Organisation northwind.example', id:'organizations/900011223344', perm:'resourcemanager.organizations.getIamPolicy' },
];
const PERMS = [...new Set(GAPS.map(g => g.perm))], ROLE = 'roles/iam.securityReviewer';
const MESSAGE = `Hello, could you give me ${ROLE} (Security Reviewer) on the organisation northwind.example?\n\nAccount: ${ME}\n\nI can't read who has access on:\n${GAPS.map(g => `- ${g.what} (${g.id})`).join('\n')}\n\nMissing permissions:\n${PERMS.map(p => `- ${p}`).join('\n')}`;
const ROWS = [['mara.lindqvist@northwind.example','Person','Owner'],['ci-deployer@northwind-prod-4481.iam.gserviceaccount.com','Service account','Editor'],['jonas.petit@northwind.example','Person','Service Account User'],['contractors@harbour-partners.example','Group, outside your domains','Deploy helper'],['backup-sync@northwind-prod-4481.iam.gserviceaccount.com','Service account','Service Account Token Creator']];
const { app, main } = shell({ page:'access', tool:'shield',
  controls:'<span class="group"><b>Missing</b><button data-case="part" class="on">Part of it</button><button data-case="all">All of it</button></span>' });
let kind = 'part', details = false, copied = 0;
const mark = `<span class="mark" title="Inherited roles unknown">${icon('lock')}<span>Inherited roles unknown</span></span>`;
function draw() {
  const all = kind === 'all';
  main.innerHTML = `<div class="toolbar"><span class="views"><button class="on">Access</button><button>Service accounts</button><button>Changes</button></span><span class="grow"></span>
      ${all ? '' : `<span class="muted">5 accounts</span> ${mark}`}<button class="btn" ${all?'disabled':''}>Export</button></div>
    ${all ? '' : `<div class="gapline">${icon('lock')}<span>Roles inherited from 3 folders and 1 organisation are not shown.</span><button class="btn plain" id="details">Details</button></div>`}
    <div class="split"><div class="body">${all ? `<div class="none">${icon('lock')}<h2>You can't see who has access</h2><p class="muted">You need the role Security Reviewer on this project or above it.<br>Ask an admin for it, then try again.</p>
        <p><button class="btn primary" id="copy">Copy request for an admin</button> <button class="btn" id="details">Details</button> <button class="btn plain" id="retry">Try again</button></p></div>`
      : `<table><thead><tr><th style="width:52%">Account</th><th>Kind</th><th>Role here</th></tr></thead><tbody>${ROWS.map(r => `<tr><td>${r[0]}</td><td>${r[1]}</td><td>${r[2]}</td></tr>`).join('')}</tbody></table>
        <p class="after">${mark.replace('Inherited roles unknown</span>','There may be more accounts and roles from above this project</span>')}</p>`}</div>
    ${details ? `<aside class="side" style="width:460px"><div class="side-head"><h2 class="grow">What could not be read</h2><button class="btn plain" id="shut" aria-label="Close">${icon('x')}</button></div>
      <div class="side-body"><table><thead><tr><th>Place</th><th style="width:72px">Needs</th></tr></thead><tbody>${GAPS.map(g => `<tr class="two"><td><div>${g.what}</div><div class="small quiet">${g.id}</div></td><td>${PERMS.indexOf(g.perm)+1}</td></tr>`).join('')}</tbody></table>
      <h3>Missing permissions</h3>${PERMS.map((p,i) => `<div class="perm"><span class="quiet">${i+1}</span><span class="mono">${p}</span></div>`).join('')}
      <h3>A role that gives both</h3><div class="mono">${ROLE}</div>
      <h3>Message for an admin</h3><pre class="pre msg">${esc(MESSAGE)}</pre></div>
      <div class="foot"><button class="btn" id="copy">Copy request for an admin</button></div></aside>` : ''}</div>
    <div class="status"><span>${all ? 'Nothing was read' : 'Roles on this project only'}</span><span>Read just now</span></div>`;
}
main.addEventListener('click', e => {
  const t = e.target.closest('button'); if (!t) return;
  if (t.id === 'details') details = true;
  if (t.id === 'shut') details = false;
  if (t.id === 'retry') return toast('Tried again. Still not allowed.');
  if (t.id === 'copy') { setCopies(++copied); toast('Request copied. It is also kept in Copies.'); return; }
  draw(); setCopies(copied);
});
$('.proto').addEventListener('click', e => { const c = e.target.dataset.case; if (!c) return; kind = c; details = false; $$('[data-case]').forEach(b => b.classList.toggle('on', b.dataset.case === c)); draw(); });
document.addEventListener('keydown', e => { if (e.key === 'Escape' && details) { details = false; draw(); } });
document.head.insertAdjacentHTML('beforeend', `<style>
.gapline { display:flex; gap:var(--sm); align-items:center; padding:var(--xs) var(--md); border-bottom:1px solid var(--line); color:var(--warning); }
.gapline span { color:var(--text); min-width:0; }
.mark { display:inline-flex; gap:6px; align-items:center; color:var(--warning); font-size:12px; }
.after { padding:0 var(--sm); }
.none { text-align:center; padding:var(--xxl); margin-top:80px; } .none > svg { width:32px; height:32px; color:var(--quiet); }
tr.two td { height:48px; }
h3 { font-size:12px; line-height:18px; font-weight:500; color:var(--quiet); margin:var(--xl) 0 var(--sm); }
.perm { display:flex; gap:var(--sm); overflow-wrap:anywhere; }
.msg { border:1px solid var(--line); border-radius:var(--radius); padding:var(--md); background:var(--card); }
.foot { position:sticky; bottom:0; padding:var(--md); background:var(--popup); border-top:1px solid var(--line); margin-top:auto; } .foot .btn { width:100%; justify-content:center; }
</style>`);
const s = new URLSearchParams(location.search);
if (s.get('case')) $(`[data-case="${s.get('case')}"]`).click();
details = !!s.get('details'); draw();
