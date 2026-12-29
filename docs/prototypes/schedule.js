const JOBS = [
  { id:'nightly-invoice-run', about:'Builds the invoices of the day', cron:'0 2 * * *', words:'Every day at 02:00', zone:'Europe/Berlin', next:'Tomorrow, 02:00', last:'Today, 02:00', result:'fail', code:'504 Deadline exceeded after 180 s', target:'POST https://invoice-render.internal.northwind.example/run', paused:false },
  { id:'sync-exchange-rates', about:'Reads the rates of the central bank', cron:'*/15 * * * *', words:'Every 15 minutes', zone:'UTC', next:'In 6 minutes', last:'9 minutes ago', result:'ok', code:'200 OK in 0.8 s', target:'POST https://orders-worker.internal.northwind.example/rates', paused:false },
  { id:'expire-baskets', about:'Empties baskets older than 2 days', cron:'0 * * * *', words:'Every hour', zone:'UTC', next:'In 21 minutes', last:'39 minutes ago', result:'ok', code:'200 OK in 3.1 s', target:'Pub/Sub topic basket-expiry', paused:false },
  { id:'weekly-report', about:'Mails the sales report', cron:'30 6 * * 1', words:'Mondays at 06:30', zone:'Europe/Berlin', next:'Not while paused', last:'15 Dec, 06:30', result:'ok', code:'200 OK in 12 s', target:'POST https://notify.internal.northwind.example/report', paused:true },
];
const QUEUES = [
  { id:'emails', waiting:'1,284', rate:'50 per second', parallel:100, retries:'5 attempts, 10 s to 1 h apart', paused:false, oldest:'14 minutes' },
  { id:'payment-capture', waiting:'3', rate:'10 per second', parallel:5, retries:'20 attempts, 1 s to 10 min apart', paused:false, oldest:'40 seconds' },
  { id:'reindex', waiting:'0', rate:'500 per second', parallel:1000, retries:'3 attempts, 1 s apart', paused:true, oldest:'No tasks' },
];
const TASKS = [
  { id:'capture-ord_77120', when:'Now', tries:4, last:'503 Service unavailable', url:'POST https://checkout-api.internal.northwind.example/capture', body:'{\n  "order": "ord_77120",\n  "amount": 4200,\n  "currency": "EUR"\n}' },
  { id:'capture-ord_77188', when:'In 2 minutes', tries:1, last:'429 Too many requests', url:'POST https://checkout-api.internal.northwind.example/capture', body:'{\n  "order": "ord_77188",\n  "amount": 990,\n  "currency": "EUR"\n}' },
  { id:'capture-ord_77190', when:'In 3 minutes', tries:0, last:'', url:'POST https://checkout-api.internal.northwind.example/capture', body:'{\n  "order": "ord_77190",\n  "amount": 12500,\n  "currency": "EUR"\n}' },
];
const PROJECT = 'northwind-prod-4481';
const q = new URLSearchParams(location.search);
let kind = q.get('kind') || 'Scheduler', job = q.get('job'), queue = q.get('queue'), task = q.get('task'), readOnly = !q.has('write'), ask = null, find = '';
// Only known names from the address reach the page.
if (kind !== 'Tasks') kind = 'Scheduler';
if (!JOBS.some(j => j.id === job)) job = null;
if (!QUEUES.some(x => x.id === queue)) queue = null;
if (!TASKS.some(t => t.id === task)) task = null;
const { app, main } = shell({ page:'schedule', tool:'clock', controls:'<span class="group"><b>Read-only</b><button id="ro">Switch</button></span>' });
const state = (cls, name, word) => `<span class="status-word ${cls}">${icon(name)}${word}</span>`;
const running = p => p ? state('off','pause','Paused') : state('good','ok','Running');
const outcome = j => j.result === 'ok' ? state('good','ok','Succeeded') : state('bad','fail','Failed');
const facts = list => `<dl class="facts">${list.map(([a,b]) => `<div><dt>${a}</dt><span>${b}</span></div>`).join('')}</dl>`;
const act = (label, what, primary) => `<button class="btn ${primary ? 'primary' : ''}" data-ask="${what}" ${readOnly ? 'disabled title="Turn Read-only off to change things"' : ''}>${label}</button>`;
const table = (head, rows) => `<div class="list"><table><colgroup>${head.map(h => `<col style="width:${h[1]}">`).join('')}</colgroup>
  <thead><tr>${head.map(h => `<th class="${h[2] || ''}">${h[0]}</th>`).join('')}</tr></thead><tbody>${rows.join('') || `<tr><td colspan="${head.length}" class="muted">Nothing matches.</td></tr>`}</tbody></table></div>`;
const has = t => t.toLowerCase().includes(find.toLowerCase());
function content() {
  if (kind === 'Scheduler') return table([['Job','28%'],['Schedule','22%'],['Next run','18%'],['Last run','18%'],['State','14%']],
    [...JOBS].sort((a,b) => (b.result === 'fail') - (a.result === 'fail')).filter(j => has(j.id)).map(j => `<tr tabindex="0" data-job="${j.id}" class="${j.id===job?'on':''}"><td><b>${j.id}</b><span class="sub">${j.about}</span></td><td>${j.words}<span class="sub mono">${j.cron}, ${j.zone}</span></td><td>${j.next}</td><td>${outcome(j)}<span class="sub">${j.last}</span></td><td>${running(j.paused)}</td></tr>`));
  if (!queue) return table([['Queue','26%'],['Waiting','12%','num'],['Oldest task','18%'],['Sends at most','18%'],['At once','10%','num'],['State','16%']],
    QUEUES.filter(x => has(x.id)).map(x => `<tr tabindex="0" data-queue="${x.id}"><td><b>${x.id}</b></td><td class="num">${x.waiting}</td><td>${x.oldest}</td><td>${x.rate}</td><td class="num">${x.parallel}</td><td>${running(x.paused)}</td></tr>`));
  const x = QUEUES.find(y => y.id === queue);
  return `<p class="muted">${x.waiting} waiting. ${x.rate}, ${x.parallel} at once. ${x.retries}.</p>` + table([['Task','40%'],['Next try','25%'],['Tries','15%','num'],['Answer','20%']],
    (x.waiting === '0' ? [] : TASKS).filter(t => has(t.id)).map(t => `<tr tabindex="0" data-task="${t.id}" class="${t.id===task?'on':''}"><td><b>${t.id}</b></td><td>${t.when}</td><td class="num">${t.tries}</td><td>${t.last ? state('bad','fail',t.last.slice(0,3)) : state('wait','clock','None')}</td></tr>`));
}
const side = (label, title, body) => `<aside class="side" aria-label="${label}"><div class="side-head"><h2>${title}</h2><span class="grow"></span><button class="btn plain" data-close aria-label="Close">${icon('x')}</button></div><div class="side-body">${body}</div></aside>`;
function panel() {
  const j = kind === 'Scheduler' && JOBS.find(x => x.id === job);
  if (j) return side('Job', j.id, `${running(j.paused)}<div class="bar">${act('Run now','run',true)}${act(j.paused ? 'Resume' : 'Pause', j.paused ? 'resume' : 'pause')}</div>
    <h3>Last run</h3>${facts([['Result', outcome(j)],['Answer', j.code],['Started', j.last]])}
    <div class="bar"><button class="btn" data-note="Would open Logs, filtered to the runs of ${j.id}.">${icon('log')} Earlier runs in Logs</button></div>
    <h3>Schedule</h3>${facts([['When', j.words],['Cron', `<span class="mono">${j.cron}</span>`],['Time zone', j.zone],['Next', j.next]])}
    <h3>Sends</h3><div class="cmd mono">${j.target}</div>`);
  const t = kind === 'Tasks' && queue && TASKS.find(x => x.id === task);
  if (t) return side('Task', t.id, `<div class="bar">${act('Run now','task',true)}</div>${facts([['Next try', t.when],['Tries', t.tries],['Last answer', t.last || 'None']])}
    <h3>Sends</h3><div class="cmd mono">${t.url}</div><h3>Body</h3><pre class="pre cmd">${esc(t.body)}</pre><button class="btn" data-note="Copied">${icon('copy')} Copy body</button>`);
  return '';
}
const ASK = {
  run:() => [`Run ${job} now?`, 'It sends the request once, straight away. The schedule does not change.', 'Run now', 'Started'],
  pause:() => [`Pause ${job}?`, 'No runs until someone resumes it. Runs that are missed are not made up.', 'Pause job', 'Paused'],
  resume:() => [`Resume ${job}?`, 'It runs again at its next scheduled time.', 'Resume job', 'Resumed'],
  task:() => [`Run ${task} now?`, 'It sends this task straight away, even if the queue is paused. If it succeeds, the task is gone.', 'Run task', 'Sent'],
  qpause:() => [`Pause the queue ${queue}?`, 'New tasks are still accepted and wait. Nothing is sent until someone resumes it.', 'Pause queue', 'Paused'],
  qresume:() => [`Resume the queue ${queue}?`, 'The waiting tasks are sent, up to the rate of the queue.', 'Resume queue', 'Resumed'],
};
function question() {
  if (!ask) return '';
  const [title, fact, button] = ASK[ask]();
  return `<div class="scrim"></div><div class="pop ask" role="dialog" aria-label="${title}"><h2>${title}</h2><div class="strip">This is production. ${fact}</div>
    <label>Type <b>${PROJECT}</b> to go on<input class="field" id="name" autocomplete="off"></label>
    <div class="buttons"><button class="btn" id="cancel">Cancel</button><button class="btn primary" id="ok" disabled>${button}</button></div></div>`;
}
function draw() {
  const x = queue && QUEUES.find(y => y.id === queue);
  $('#ro').textContent = readOnly ? 'Turn off' : 'Turn on';
  $('.top .group.muted').innerHTML = readOnly ? `${icon('lock')} Read-only` : 'Changes allowed';
  main.innerHTML = `<div class="toolbar">${kind === 'Tasks' && x ? `<span class="crumbs"><button data-up>Queues</button> ${icon('chev')} <h2>${queue}</h2></span> ${running(x.paused)}`
      : `<span class="seg">${['Scheduler','Tasks'].map(k => `<button data-kind="${k}" class="${k===kind?'on':''}">${k === 'Tasks' ? 'Task queues' : 'Scheduled jobs'}</button>`).join('')}</span>`}
    <span class="grow"></span><input class="field" id="find" placeholder="${kind === 'Scheduler' ? 'Find a job' : queue ? 'Find a task' : 'Find a queue'}" value="${esc(find)}" style="width:220px"><button class="btn" data-note="Read again">Refresh</button>
    ${kind === 'Tasks' && x ? act(x.paused ? 'Resume queue' : 'Pause queue', x.paused ? 'qresume' : 'qpause') : ''}</div>
    <div class="split"><div class="body"><div class="page" id="list">${content()}</div></div>${panel()}</div>
    <div class="status"><span>${kind === 'Scheduler' ? '4 jobs in europe-west1, failed first' : queue ? `${x.waiting === '0' ? 0 : 3} of ${x.waiting} tasks, next first` : '3 queues in europe-west1'}</span><span>Read 20 seconds ago</span></div>${question()}`;
  if (ask) $('#cancel').focus();
}
function row(d) { if (d.job) job = d.job; else if (d.task) task = d.task; else { queue = d.queue; find = ''; } draw(); }
main.addEventListener('click', e => {
  const t = e.target.closest('button, [data-job], [data-queue], [data-task]'); if (!t) return;
  const d = t.dataset;
  if (d.job || d.queue || d.task) return row(d);
  if (d.note) return toast(d.note);
  if (d.kind) { kind = d.kind; job = queue = task = null; find = ''; }
  if ('up' in d) { queue = task = null; find = ''; }
  if ('close' in d) job = task = null;
  if (d.ask) ask = d.ask;
  if (t.id === 'cancel') ask = null;
  if (t.id === 'ok') {
    const done = ASK[ask]()[3], j = JOBS.find(x => x.id === job), x = QUEUES.find(y => y.id === queue);
    if (ask === 'pause' || ask === 'resume') { j.paused = ask === 'pause'; j.next = j.paused ? 'Not while paused' : 'At the next scheduled time'; }
    if (ask === 'qpause' || ask === 'qresume') x.paused = ask === 'qpause';
    ask = null; draw(); return toast(done);
  }
  draw();
});
main.addEventListener('input', e => {
  if (e.target.id === 'find') { find = e.target.value; $('#list').innerHTML = content(); }
  if (e.target.id === 'name') $('#ok').disabled = e.target.value !== PROJECT;
});
main.addEventListener('keydown', e => { const d = e.target.dataset; if (e.key === 'Enter' && (d.job || d.queue || d.task)) row(d); });
document.addEventListener('keydown', e => { if (e.key !== 'Escape') return; if (ask) ask = null; else if (job || task) job = task = null; else queue = null; draw(); });
$('#ro').onclick = () => { readOnly = !readOnly; ask = null; draw(); };
draw();
const asked = q.get('ask'), about = { run:job, pause:job, resume:job, task, qpause:queue, qresume:queue };
if (Object.hasOwn(about, asked) && about[asked]) { ask = asked; draw(); }
