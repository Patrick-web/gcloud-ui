// The strip above the app and the frame of the app, shared by the mock-ups.
const P = {
  search:'<circle cx="7" cy="7" r="4.5"/><path d="m10.5 10.5 3 3"/>', lock:'<rect x="3" y="7" width="10" height="7" rx="1.5"/><path d="M5 7V5a3 3 0 0 1 6 0v2"/>',
  db:'<ellipse cx="8" cy="4" rx="5" ry="2"/><path d="M3 4v8c0 1.1 2.2 2 5 2s5-.9 5-2V4M3 8c0 1.1 2.2 2 5 2s5-.9 5-2"/>',
  box:'<path d="M2 3h12v3H2zM3 6v7h10V6M6 9h4"/>', shield:'<path d="M8 2 3 4v4c0 3 2 5 5 6 3-1 5-3 5-6V4zM6 8l1.5 1.5L10 7"/>',
  log:'<path d="M4 2h6l3 3v9H4zM6 8h5M6 11h5"/>', copy:'<rect x="5" y="5" width="8" height="9" rx="1.5"/><path d="M11 5V3.5A1.5 1.5 0 0 0 9.500 2h-5A1.500 1.500 0 0 0 3 3.500V9.500A1.500 1.500 0 0 0 4.500 11H5"/>',
  gear:'<circle cx="8" cy="8" r="2.2"/><path d="M8 1.500v2M8 12.500v2M1.500 8h2M12.500 8h2M3.400 3.400l1.400 1.400M11.200 11.200l1.400 1.400M12.600 3.400l-1.400 1.400M4.800 11.200l-1.400 1.400"/>',
  folder:'<path d="M2 4h4l1.500 2H14v7H2z"/>', file:'<path d="M4 2h5l3 3v9H4zM9 2v3h3"/>', chev:'<path d="m6 4 4 4-4 4"/>', left:'<path d="m10 4-4 4 4 4"/>', down:'<path d="m4 6 4 4 4-4"/>',
  x:'<path d="m4 4 8 8M12 4l-8 8"/>', pin:'<path d="M6 2h4l-.5 4 2 3h-7l2-3zM8 9v5"/>', help:'<circle cx="8" cy="8" r="6"/><path d="M6.200 6.200c.2-2 3.600-2 3.600 0 0 1.300-1.800 1.400-1.800 2.800M8 11.200v.2"/>',
  pkg:'<path d="M8 1.5 14 5v6l-6 3.500L2 11V5zM2 5l6 3.500L14 5M8 8.500v6"/>', clock:'<circle cx="8" cy="8" r="6"/><path d="M8 4.500V8l2.500 1.500"/>',
  ok:'<circle cx="8" cy="8" r="6"/><path d="m5.500 8 1.800 1.800L10.800 6"/>', fail:'<circle cx="8" cy="8" r="6"/><path d="m6 6 4 4M10 6l-4 4"/>',
  pause:'<circle cx="8" cy="8" r="6"/><path d="M6.500 6v4M9.500 6v4"/>', play:'<path d="M5 3.500 12 8l-7 4.500z"/>',
  warn:'<path d="M8 2 1.500 13.500h13zM8 6.500v3M8 11.500v.2"/>', back:'<path d="M13 8H3M7 4 3 8l4 4"/>'
};
const icon = n => `<svg class="i" viewBox="0 0 16 16" aria-hidden="true">${P[n]}</svg>`;
const $ = (s, r = document) => r.querySelector(s);
const $$ = (s, r = document) => [...r.querySelectorAll(s)];
const esc = t => String(t).replace(/[&<>"]/g, c => ({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;'}[c]));
const PAGES = [['copies','1 Copies'],['cards','2 Explanations'],['access','3 Access errors'],['columns','4 Storage columns'],['time','5 Time picker'],['registry','6 Artifact Registry'],['schedule','7 Scheduler and Tasks']];

function shell({ page, tool, controls = '', copies = 0, path = 'northwind-prod-4481', note = 'Invented data. Nothing is saved.' }) {
  const q = new URLSearchParams(location.search);
  const theme = q.get('theme') || localStorage.getItem('proto-theme') || 'dark';
  $('.proto').innerHTML = `<span class="group">${PAGES.map(([f, n]) => `<button data-go="${f}" class="${f === page ? 'on' : ''}">${n}</button>`).join('')}</span>
    <span class="group"><b>Theme</b><button data-theme-set="light">Light</button><button data-theme-set="dark">Dark</button></span>
    <span class="group"><b>Window</b><button data-frame="" class="on">Full</button><button data-frame="1000px">1000 wide</button></span>${controls}<span class="note">${note}</span>`;
  const app = $('.app');
  const rail = (n, t) => `<div class="${t === tool ? 'on' : ''}" data-rail="${t}" title="${n}">${icon(t)}</div>`;
  app.innerHTML = `<header class="top"><span class="path">${icon('folder')}<span class="name">Northwind Production</span><span class="quiet">${path}</span></span><span class="badge prod">PRODUCTION</span>
    <span class="right"><span class="group muted">${icon('lock')} Read-only</span><span class="find">${icon('search')} Find anything <kbd>⌘K</kbd></span></span></header>
    <nav class="rail">${rail('Spanner','db')}${rail('Storage','box')}${rail('IAM','shield')}${rail('Logs','log')}${rail('Artifact Registry','pkg')}${rail('Scheduler and Tasks','clock')}<div class="gap"></div>
    <div class="${tool === 'copy' ? 'on' : ''}" data-rail="copy" title="Copies" ${copies ? '' : 'hidden'}>${icon('copy')}<i>${copies}</i></div>${rail('Settings','gear')}</nav>
    <main class="tool"></main>`;
  const setTheme = t => { app.dataset.theme = t; localStorage.setItem('proto-theme', t); $$('[data-theme-set]').forEach(b => b.classList.toggle('on', b.dataset.themeSet === t)); };
  setTheme(theme);
  $('.proto').addEventListener('click', e => {
    const b = e.target.closest('button'); if (!b) return;
    if (b.dataset.go) location.href = b.dataset.go + '.html';
    if (b.dataset.themeSet) setTheme(b.dataset.themeSet);
    if ('frame' in b.dataset) { app.style.setProperty('--frame', b.dataset.frame || 'none'); $$('[data-frame]').forEach(x => x.classList.toggle('on', x === b)); }
  });
  if (q.get('w')) app.style.setProperty('--frame', q.get('w') + 'px');
  return { app, main: $('main') };
}
function toast(text) {
  $('.toast')?.remove();
  const t = document.createElement('div'); t.className = 'toast'; t.setAttribute('role', 'status'); t.textContent = text;
  $('.app').append(t); setTimeout(() => t.remove(), 5000);
}
const setCopies = n => { const d = $('[data-rail="copy"]'); d.hidden = !n; $('i', d).textContent = n; };
