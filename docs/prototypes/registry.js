const HOST = 'europe-west1-docker.pkg.dev/northwind-prod-4481';
const REPOS = [
  { id:'services', format:'Docker', place:'europe-west1', size:'48.2 GB', when:'12 minutes ago', about:'Images of the backend services', cleanup:'Keeps the last 20 versions, deletes untagged after 30 days' },
  { id:'web', format:'Docker', place:'europe-west1', size:'6.1 GB', when:'2 hours ago', about:'Front end images', cleanup:'None. Nothing is ever deleted' },
  { id:'libs-npm', format:'npm', place:'europe-west1', size:'212 MB', when:'3 days ago', about:'Shared packages', cleanup:'None. Nothing is ever deleted' },
  { id:'libs-go', format:'Go', place:'europe-west1', size:'38 MB', when:'26 Nov', about:'Go modules', cleanup:'None. Nothing is ever deleted' },
];
const PKGS = {
  services:[['checkout-api',214,'18.4 GB','12 minutes ago'],['orders-worker',167,'14.0 GB','Yesterday'],['invoice-render',88,'11.9 GB','4 days ago'],['notify',41,'3.9 GB','18 Nov']],
  web:[['storefront',96,'4.8 GB','2 hours ago'],['backoffice',33,'1.3 GB','12 Dec']],
  'libs-npm':[['@northwind/ui',57,'180 MB','3 days ago'],['@northwind/money',12,'32 MB','2 Oct']],
  'libs-go':[['northwind.dev/money',9,'38 MB','26 Nov']],
};
const VERSIONS = [
  { tags:['latest','v2.41.0'], digest:'sha256:9f2c41aa7b0e5d13c8a4f6e2b19d70c4a5e8f3b6d2c1a09e7f4b8d5c3a6e1f20', size:'88.4 MB', when:'12 minutes ago' },
  { tags:['v2.40.3'], digest:'sha256:1b7de0c49a2f8836e5d1c7b4a09f3e62d8c5b1a7f4e2096d3c8b5a1e7f4d2c90', size:'88.1 MB', when:'Yesterday' },
  { tags:['v2.40.2'], digest:'sha256:c04a9e17f3b82d65a1c9e7f40b5d2836e9a1c7f5b3d08e26a4c9f1b7d5e3a812', size:'87.9 MB', when:'3 days ago' },
  { tags:[], digest:'sha256:77e1b3a9c5f20d84e6b1a7c3f9d05e28b4a6c1e7f3d9052a8c4e6b0f2d8a1c35', size:'87.9 MB', when:'3 days ago' },
  { tags:['hotfix-timeout'], digest:'sha256:4ad86f20b9c1e75a3d8f04b6c2e9a1d75f3b8c0e6a2d94f1b7c5e3a9d0f6b248', size:'86.2 MB', when:'12 Dec' },
];
const q = new URLSearchParams(location.search);
let repo = q.get('repo'), pkg = q.get('pkg'), ver = q.has('ver') ? +q.get('ver') : null, by = 'tag', find = '', state = q.get('state') || 'data', view = 'Packages';
const { app, main } = shell({ page:'registry', tool:'pkg',
  controls:`<span class="group"><b>State</b><select id="state">${['data','loading','empty','no access'].map(s => `<option ${s===state?'selected':''}>${s}</option>`).join('')}</select></span>` });
// Only known names from the address reach the page.
if (!REPOS.some(r => r.id === repo)) repo = null;
if (!repo || !PKGS[repo].some(p => p[0] === pkg)) pkg = null;
if (!pkg || !VERSIONS[ver]) ver = null;
if (!['data','loading','empty','no access'].includes(state)) state = 'data';
const short = d => d.slice(7, 19);
const has = t => t.toLowerCase().includes(find.toLowerCase());
const command = (r, v) => {
  if (r.format === 'npm') return `npm install ${pkg}@${v.tags[1] || v.tags[0] || short(v.digest)}`;
  if (r.format === 'Go') return `go get ${pkg}@${v.tags[1] || v.tags[0] || short(v.digest)}`;
  return `docker pull ${HOST}/${r.id}/${pkg}` + (by === 'tag' && v.tags.length ? `:${v.tags.at(-1)}` : `@${v.digest}`);
};
const table = (head, rows) => `<div class="list"><table><colgroup>${head.map(h => `<col style="width:${h[1]}">`).join('')}</colgroup>
  <thead><tr>${head.map(h => `<th class="${h[2] || ''}">${h[0]}</th>`).join('')}</tr></thead><tbody>${rows.join('') || `<tr><td colspan="${head.length}" class="muted">Nothing matches "${esc(find)}".</td></tr>`}</tbody></table></div>`;
function content() {
  const r = REPOS.find(x => x.id === repo);
  if (!r) return table([['Repository','40%'],['Format','14%'],['Location','18%'],['Size','12%','num'],['Last push','16%']],
    REPOS.filter(x => has(x.id)).map(x => `<tr tabindex="0" data-open="repo:${x.id}"><td><b>${x.id}</b><span class="sub">${x.about}</span></td><td>${x.format}</td><td>${x.place}</td><td class="num">${x.size}</td><td>${x.when}</td></tr>`));
  if (!pkg && view === 'Settings') return `<dl class="facts" style="max-width:760px">${[['Format', r.format],['Location', r.place],['Size', r.size],['Address', `${HOST}/${r.id}`],['Cleanup', r.cleanup]].map(([a,b]) => `<div><dt>${a}</dt><span>${b}</span></div>`).join('')}</dl>`;
  if (!pkg) return table([[r.format === 'Docker' ? 'Image' : 'Package','46%'],['Versions','14%','num'],['Size','16%','num'],['Last push','24%']],
    PKGS[r.id].filter(x => has(x[0])).map(([n,c,s,w]) => `<tr tabindex="0" data-open="pkg:${n}"><td><b>${n}</b></td><td class="num">${c}</td><td class="num">${s}</td><td>${w}</td></tr>`));
  return table([['Tags','36%'],['Digest','28%'],['Size','16%','num'],['Pushed','20%']],
    VERSIONS.map((v,i) => [v,i]).filter(([v]) => has(v.tags.join(' ') + v.digest)).map(([v,i]) => `<tr tabindex="0" data-open="ver:${i}" class="${i===ver?'on':''}"><td>${v.tags.map(t => `<span class="tag">${t}</span>`).join('') || '<span class="quiet">untagged</span>'}</td><td class="mono">${short(v.digest)}</td><td class="num">${v.size}</td><td>${v.when}</td></tr>`));
}
function panel() {
  if (ver === null || !pkg) return '';
  const v = VERSIONS[ver], r = REPOS.find(x => x.id === repo);
  return `<aside class="side" aria-label="Version"><div class="side-head"><h2>${v.tags.at(-1) || short(v.digest)}</h2><span class="grow"></span><button class="btn plain" data-close aria-label="Close">${icon('x')}</button></div>
    <div class="side-body">${r.format === 'Docker' && v.tags.length ? `<span class="seg"><button data-by="tag" class="${by==='tag'?'on':''}">By tag</button><button data-by="digest" class="${by==='digest'?'on':''}">By digest</button></span>` : ''}
    <div class="cmd mono">${esc(command(r, v))}</div>
    <button class="btn primary" data-copy="${esc(command(r, v))}">${icon('copy')} Copy ${r.format === 'Docker' ? 'pull' : 'install'} command</button>
    <h3>Details</h3><dl class="facts">${[['Tags', v.tags.join(', ') || 'None'],['Digest', `<span class="mono">${v.digest}</span>`],['Size', v.size],['Pushed', v.when]].map(([a,b]) => `<div><dt>${a}</dt><span>${b}</span></div>`).join('')}</dl></div></aside>`;
}
function draw() {
  const crumbs = [['Repositories',''], repo && [repo,'repo'], pkg && [pkg,'pkg']].filter(Boolean);
  const bar = `<div class="toolbar"><span class="crumbs">${crumbs.map(([n,k], i) => i === crumbs.length - 1 ? `<h2>${n}</h2>` : `<button data-up="${k}">${n}</button> ${icon('chev')}`).join(' ')}</span>
    ${repo && !pkg ? `<span class="seg">${['Packages','Settings'].map(t => `<button data-view="${t}" class="${t===view?'on':''}">${t}</button>`).join('')}</span>` : ''}
    <span class="grow"></span><input class="field" id="find" placeholder="${pkg ? 'Find a tag or digest' : repo ? 'Find a package' : 'Find a repository'}" value="${esc(find)}" style="width:240px"><button class="btn" data-refresh>Refresh</button></div>`;
  const middle = { loading:'<div class="page">' + '<div class="ghost"></div>'.repeat(6) + '</div>',
    empty:'<div class="middle"><h2>No repositories</h2><p class="muted">Artifact Registry keeps the images and packages you build. This project has none yet.</p><button class="btn primary" data-copy="gcloud artifacts repositories create NAME --repository-format=docker --location=europe-west1">Copy the command that creates one</button></div>',
    'no access':'<div class="middle"><h2>You can\'t list repositories</h2><p class="muted">Your account has no permission in northwind-prod-4481. Ask an admin for the role Artifact Registry Reader.</p><button class="btn primary" data-copy="Please grant me roles/artifactregistry.reader on northwind-prod-4481.">Copy request for an admin</button><p class="small quiet mono">PERMISSION_DENIED: artifactregistry.repositories.list</p></div>' }[state];
  main.innerHTML = bar + (middle || `<div class="split"><div class="body"><div class="page" id="list">${content()}</div></div>${panel()}</div>
    <div class="status"><span>${pkg ? `5 of ${PKGS[repo].find(x => x[0] === pkg)[1]} versions, newest first` : repo ? `${PKGS[repo].length} packages` : '4 repositories'}</span><span>Read 20 seconds ago. This tool only reads</span></div>`);
}
function open(t) {
  const [k, v] = [t.slice(0, t.indexOf(':')), t.slice(t.indexOf(':') + 1)];
  if (k === 'ver') ver = +v; else { find = ''; view = 'Packages'; ver = null; if (k === 'repo') repo = v; else pkg = v; }
  draw();
}
function up(k) { find = ''; ver = null; pkg = null; if (!k) repo = null; draw(); }
main.addEventListener('click', e => {
  const t = e.target.closest('button, [data-open]'); if (!t) return;
  const d = t.dataset;
  if (d.open) return open(d.open);
  if ('up' in d) return up(d.up);
  if (d.copy) { navigator.clipboard?.writeText(d.copy).catch(() => {}); return toast('Copied'); }
  if ('close' in d) ver = null;
  if (d.by) by = d.by;
  if (d.view) view = d.view;
  if ('refresh' in d) return toast('Read again');
  draw();
});
main.addEventListener('input', e => { if (e.target.id === 'find') { find = e.target.value; $('#list').innerHTML = content(); } });
main.addEventListener('keydown', e => { if (e.key === 'Enter' && e.target.dataset.open) open(e.target.dataset.open); });
document.addEventListener('keydown', e => {
  if (e.key === 'Escape') { if (ver !== null) { ver = null; draw(); } else if (pkg) up('repo'); else if (repo) up(''); }
  if ((e.key === 'ArrowDown' || e.key === 'ArrowUp') && ver !== null) { e.preventDefault(); ver = Math.max(0, Math.min(VERSIONS.length - 1, ver + (e.key === 'ArrowDown' ? 1 : -1))); draw(); }
});
$('#state').onchange = e => { state = e.target.value; draw(); };
draw();
