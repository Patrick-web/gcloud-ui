// Invented log entries for the prototype. Nothing here comes from a real project.
// The shapes follow Google's LogEntry: resource, severity, httpRequest, trace and the three payloads.
(function () {
  'use strict';
  const PROJECT = 'northwind-prod-4481';
  const NOW = Date.UTC(2026, 11, 28, 11, 32, 10);
  const DAY = 24 * 3600 * 1000;
  const START = NOW - DAY;
  const INCIDENT = [NOW - 27 * 60000, NOW - 13 * 60000];
  const DEPLOY_AT = INCIDENT[0] - 95 * 1000;
  const SEVERITIES = ['DEFAULT', 'DEBUG', 'INFO', 'NOTICE', 'WARNING', 'ERROR', 'CRITICAL', 'ALERT', 'EMERGENCY'];

  function mulberry32(a) {
    return function () {
      a |= 0; a = (a + 0x6d2b79f5) | 0;
      let t = Math.imul(a ^ (a >>> 15), 1 | a);
      t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
      return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
    };
  }
  let rnd = mulberry32(4481);
  const pick = (list) => list[Math.floor(rnd() * list.length)];
  const int = (lo, hi) => lo + Math.floor(rnd() * (hi - lo + 1));
  const hex = (n) => { let s = ''; while (s.length < n) s += Math.floor(rnd() * 16).toString(16); return s; };
  const chance = (p) => rnd() < p;

  const REGION = 'europe-west1';
  const RUN = {
    'storefront-web': { rev: 'storefront-web-00117-qav', lang: 'node' },
    'checkout-api': { rev: 'checkout-api-00041-teb', lang: 'go' },
    'payments-worker': { rev: 'payments-worker-00023-lom', lang: 'python' },
    'inventory-api': { rev: 'inventory-api-00058-zid', lang: 'go' },
  };
  const NEW_REV = 'checkout-api-00042-xuz';
  const PATHS = ['/', '/products', '/products/garden-chair-oak', '/products/lamp-brass-small', '/cart', '/search?q=table', '/account/orders', '/static/app.4f1c.js', '/static/site.9a2e.css', '/healthz'];
  const AGENTS = ['Mozilla/5.0 (Macintosh; Intel Mac OS X 14_6) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.1 Safari/605.1.15', 'Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/141.0.0.0 Safari/537.36', 'Mozilla/5.0 (iPhone; CPU iPhone OS 19_1 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Mobile/15E148', 'GoogleHC/1.0', 'northwind-mobile/5.2.0 (Android 16)'];
  const PEOPLE = ['amara.osei@northwind.example', 'jonas.lindqvist@northwind.example', 'priya.raman@northwind.example'];
  const ROBOTS = ['ci-deployer@northwind-prod-4481.iam.gserviceaccount.com', 'checkout-runtime@northwind-prod-4481.iam.gserviceaccount.com', 'report-builder@northwind-prod-4481.iam.gserviceaccount.com'];
  const ip = () => `203.0.113.${int(1, 254)}`;

  const entries = [];
  let serial = 0;

  function iso(t, micros) {
    const d = new Date(t).toISOString();
    return d.slice(0, 23) + String(micros).padStart(3, '0') + 'Z';
  }
  function base(t, severity, logId, resource) {
    serial++;
    return {
      insertId: hex(8) + '-' + serial.toString(36),
      timestamp: iso(t, int(0, 999)),
      receiveTimestamp: iso(t + int(40, 900), int(0, 999)),
      severity,
      logName: `projects/${PROJECT}/logs/${logId}`,
      resource,
      _t: t,
    };
  }
  const runResource = (service, t) => ({
    type: 'cloud_run_revision',
    labels: {
      project_id: PROJECT, location: REGION, service_name: service, configuration_name: service,
      revision_name: service === 'checkout-api' && t >= DEPLOY_AT ? NEW_REV : RUN[service].rev,
    },
  });
  const traceName = (id) => `projects/${PROJECT}/traces/${id}`;

  function requestLog(service, t, req, trace) {
    const sev = req.status >= 500 ? 'ERROR' : req.status >= 400 ? 'WARNING' : 'INFO';
    const e = base(t, sev, 'run.googleapis.com%2Frequests', runResource(service, t));
    e.httpRequest = {
      requestMethod: req.method, requestUrl: `https://${service === 'storefront-web' ? 'shop.northwind.example' : service + '.internal.northwind.example'}${req.path}`,
      status: req.status, requestSize: String(int(180, 2400)), responseSize: String(req.status >= 500 ? int(60, 140) : int(300, 48000)),
      userAgent: req.agent, remoteIp: req.ip, serverIp: `10.8.${int(0, 3)}.${int(2, 250)}`, latency: (req.ms / 1000).toFixed(6) + 's', protocol: 'HTTP/1.1',
    };
    e.labels = { instanceId: '00' + hex(22) };
    e.trace = traceName(trace); e.spanId = hex(16); e.traceSampled = true;
    return e;
  }
  function appLog(service, t, severity, payload, trace, stream) {
    const e = base(t, severity, stream || (severity === 'ERROR' || severity === 'CRITICAL' ? 'run.googleapis.com%2Fstderr' : 'run.googleapis.com%2Fstdout'), runResource(service, t));
    if (typeof payload === 'string') e.textPayload = payload; else e.jsonPayload = payload;
    e.labels = { instanceId: '00' + hex(22) };
    if (trace) { e.trace = traceName(trace); e.spanId = hex(16); e.traceSampled = true; }
    return e;
  }

  const GO_STACK = (fn) => `goroutine ${int(40, 900)} [running]:\nnorthwind.example/checkout/internal/orders.(*Store).${fn}(0xc000${hex(6)}, {0x1a2f3c0, 0xc000${hex(6)}}, {0xc000${hex(6)}, 0x24})\n\t/workspace/internal/orders/store.go:${int(80, 240)} +0x${hex(3)}\nnorthwind.example/checkout/internal/checkout.(*Service).Place(0xc000${hex(6)}, {0x1a2f3c0, 0xc000${hex(6)}}, 0xc000${hex(6)})\n\t/workspace/internal/checkout/service.go:${int(40, 200)} +0x${hex(3)}\nnorthwind.example/checkout/internal/api.(*Handler).PostCheckout(0xc000${hex(6)}, {0x1a2e8a8, 0xc000${hex(6)}}, 0xc000${hex(6)})\n\t/workspace/internal/api/checkout.go:${int(30, 120)} +0x${hex(3)}\nnet/http.HandlerFunc.ServeHTTP(0xc000${hex(6)}, {0x1a2e8a8, 0xc000${hex(6)}}, 0xc000${hex(6)})\n\t/usr/local/go/src/net/http/server.go:2220 +0x29\ngo.opentelemetry.io/contrib/instrumentation/net/http/otelhttp.(*middleware).serveHTTP(0xc000${hex(6)}, {0x1a2d1f0, 0xc000${hex(6)}}, 0xc000${hex(6)}, {0x1a1c5e0, 0xc000${hex(6)}})\n\t/go/pkg/mod/go.opentelemetry.io/contrib/instrumentation/net/http/otelhttp@v0.61.0/handler.go:179 +0xb5c\nnet/http.serverHandler.ServeHTTP({0xc000${hex(6)}}, {0x1a2d1f0, 0xc000${hex(6)}}, 0xc000${hex(6)})\n\t/usr/local/go/src/net/http/server.go:3210 +0x8e\nnet/http.(*conn).serve(0xc000${hex(6)}, {0x1a2f388, 0xc000${hex(6)}})\n\t/usr/local/go/src/net/http/server.go:2092 +0x5d0`;
  const PY_TRACE = (order) => `Traceback (most recent call last):\n  File "/app/worker/consume.py", line 88, in handle\n    receipt = self.capture(message)\n  File "/app/worker/capture.py", line 141, in capture\n    order = self.orders.get(message.order_id, timeout=4.0)\n  File "/app/worker/orders_client.py", line 57, in get\n    return self._call("GET", f"/v1/orders/{order_id}", timeout=timeout)\n  File "/app/worker/orders_client.py", line 33, in _call\n    response.raise_for_status()\n  File "/usr/local/lib/python3.13/site-packages/httpx/_models.py", line 829, in raise_for_status\n    raise HTTPStatusError(message, request=request, response=self)\nhttpx.HTTPStatusError: Server error '503 Service Unavailable' for url 'https://checkout-api.internal.northwind.example/v1/orders/${order}'`;

  function bigCart(seed) {
    const r = mulberry32(seed);
    const items = [];
    for (let i = 0; i < 260; i++) {
      items.push({ sku: 'NW-' + Math.floor(r() * 90000 + 10000), name: ['Garden chair, oak', 'Lamp, brass, small', 'Table, walnut, 180 cm', 'Rug, wool, grey', 'Shelf, pine, 5 levels'][Math.floor(r() * 5)], quantity: 1 + Math.floor(r() * 4), unit_price: { currency: 'EUR', amount: (Math.floor(r() * 90000) / 100).toFixed(2) }, warehouse: ['ams-2', 'ham-1', 'lyo-4'][Math.floor(r() * 3)], reserved: r() > 0.1 });
    }
    return { id: 'cart_' + Math.floor(r() * 1e9).toString(36), items, pricing_rules_applied: ['bulk-10', 'loyalty-silver', 'free-shipping-over-500'] };
  }

  function webRequest(t) {
    const trace = hex(32);
    const inIncident = t >= INCIDENT[0] && t <= INCIDENT[1];
    const agent = pick(AGENTS), who = ip();
    const checkout = chance(0.22);
    const path = checkout ? '/v1/checkout' : pick(PATHS);
    const method = checkout ? 'POST' : 'GET';
    const failing = checkout && inIncident && chance(0.62);
    const notFound = !checkout && chance(0.012);
    const ms = failing ? int(9800, 10400) : checkout ? int(120, 900) : int(4, 220);
    const status = failing ? pick([500, 500, 500, 503]) : notFound ? 404 : checkout ? 201 : chance(0.08) ? 304 : 200;
    const order = 'ord_' + hex(10);
    const user = 'usr_' + hex(8);
    const out = [];

    if (chance(0.3)) {
      const lb = base(t - 2, status >= 500 ? 'WARNING' : 'INFO', 'requests', { type: 'http_load_balancer', labels: { project_id: PROJECT, forwarding_rule_name: 'storefront-https', url_map_name: 'storefront-lb', backend_service_name: 'storefront-web-backend', target_proxy_name: 'storefront-https-proxy', zone: 'global' } });
      lb.httpRequest = { requestMethod: method, requestUrl: 'https://shop.northwind.example' + (checkout ? '/checkout' : path), status: status === 500 ? 502 : status, userAgent: agent, remoteIp: who, latency: ((ms + 6) / 1000).toFixed(6) + 's', responseSize: String(int(200, 40000)) };
      lb.jsonPayload = { '@type': 'type.googleapis.com/google.cloud.loadbalancing.type.LoadBalancerLogEntry', statusDetails: status >= 500 ? 'backend_timeout' : 'response_sent_by_backend', backendTargetProjectNumber: 'projects/448100001234' };
      lb.trace = traceName(trace); lb.spanId = hex(16);
      out.push(lb);
    }
    out.push(requestLog('storefront-web', t, { method, path: checkout ? '/checkout' : path, status, ms: ms + 4, agent, ip: who }, trace));
    if (!checkout) {
      if (notFound) out.push(appLog('storefront-web', t + 2, 'WARNING', { message: `No page for ${path}`, path, user_id: user }, trace));
      else if (chance(0.25)) out.push(appLog('storefront-web', t + 2, 'DEBUG', { message: `Rendered ${path} from cache`, path, cache: 'hit', render_ms: int(1, 9) }, trace));
      return out;
    }
    out.push(appLog('storefront-web', t + 3, 'INFO', { message: `Placing order for ${user}`, user_id: user, items: int(1, 6) }, trace));
    out.push(requestLog('checkout-api', t + 6, { method: 'POST', path: '/v1/checkout', status, ms, agent: 'northwind-storefront/3.14 (node-fetch)', ip: `10.8.0.${int(2, 250)}` }, trace));
    if (chance(0.03)) {
      const seed = int(1, 1e9);
      const big = appLog('checkout-api', t + 9, 'DEBUG', { message: 'Cart snapshot before pricing', user_id: user, order_id: order }, trace);
      Object.defineProperty(big.jsonPayload, 'cart', { enumerable: true, get() { return bigCart(seed); } });
      out.push(big);
    }
    if (failing) {
      out.push(appLog('checkout-api', t + ms - 40, 'WARNING', { message: `Spanner commit is slow: ${ms - 60} ms on Orders, retry 2 of 2`, order_id: order, table: 'Orders', attempt: 2 }, trace));
      out.push(appLog('checkout-api', t + ms, 'ERROR', {
        message: `Could not place order ${order}: context deadline exceeded`, error: 'rpc error: code = DeadlineExceeded desc = context deadline exceeded',
        order_id: order, user_id: user, stack_trace: GO_STACK('Insert'),
        'logging.googleapis.com/sourceLocation': { file: 'internal/checkout/service.go', line: '118', function: 'checkout.(*Service).Place' },
      }, trace));
      if (chance(0.3)) out.push(appLog('payments-worker', t + ms + int(200, 1500), 'ERROR', PY_TRACE(order), trace));
      if (chance(0.04)) out.push(appLog('checkout-api', t + ms + 3, 'CRITICAL', `panic: runtime error: invalid memory address or nil pointer dereference\n[signal SIGSEGV: segmentation violation code=0x1 addr=0x18 pc=0x${hex(6)}]\n\n` + GO_STACK('Rollback'), trace));
    } else {
      out.push(appLog('checkout-api', t + ms - 8, 'INFO', { message: `Order ${order} placed`, order_id: order, user_id: user, total: { currency: 'EUR', amount: (int(900, 89000) / 100).toFixed(2) }, spanner_ms: int(8, 60) }, trace));
      out.push(appLog('payments-worker', t + ms + int(80, 600), 'INFO', { message: `Captured payment for ${order}`, order_id: order, provider: 'paywise', provider_ref: 'pw_' + hex(14), attempt: 1 }, trace));
    }
    return out;
  }

  function background(t) {
    const inIncident = t >= INCIDENT[0] && t <= INCIDENT[1];
    const r = rnd();
    if (r < 0.3) {
      const sku = 'NW-' + int(10000, 99999);
      return [appLog('inventory-api', t, chance(0.02) ? 'WARNING' : 'INFO', chance(0.5) ? { message: `Stock for ${sku} is ${int(0, 400)}`, sku, warehouse: pick(['ams-2', 'ham-1', 'lyo-4']) } : `level=info msg="reservation released" sku=${sku} held_for=${int(2, 900)}s`)];
    }
    if (r < 0.5) {
      const e = base(t, 'INFO', 'stdout', { type: 'k8s_container', labels: { project_id: PROJECT, location: REGION + '-b', cluster_name: 'batch-cluster', namespace_name: 'reports', pod_name: 'report-builder-' + hex(5) + '-' + hex(5), container_name: 'report-builder' } });
      e.textPayload = pick([`Built report daily-sales for ${int(1, 28)} stores in ${int(2, 40)} s`, `Uploaded gs://northwind-reports-4481/daily/${hex(8)}.parquet (${int(2, 90)} MB)`, 'Waiting for the next schedule']);
      e.labels = { 'k8s-pod/app': 'report-builder', 'compute.googleapis.com/resource_name': 'gke-batch-cluster-pool-1-' + hex(8) };
      return [e];
    }
    if (r < 0.66) {
      const e = base(t, 'INFO', 'cloudaudit.googleapis.com%2Fdata_access', { type: pick(['gcs_bucket', 'spanner_instance']), labels: { project_id: PROJECT } });
      const gcs = e.resource.type === 'gcs_bucket';
      if (gcs) { e.resource.labels.bucket_name = 'northwind-reports-4481'; e.resource.labels.location = 'eu'; } else { e.resource.labels.instance_id = 'orders-main'; e.resource.labels.location = REGION; }
      e.protoPayload = {
        '@type': 'type.googleapis.com/google.cloud.audit.AuditLog', serviceName: gcs ? 'storage.googleapis.com' : 'spanner.googleapis.com',
        methodName: gcs ? pick(['storage.objects.get', 'storage.objects.list', 'storage.objects.create']) : pick(['google.spanner.v1.Spanner.ExecuteStreamingSql', 'google.spanner.v1.Spanner.Commit']),
        resourceName: gcs ? 'projects/_/buckets/northwind-reports-4481/objects/daily/' + hex(8) + '.parquet' : `projects/${PROJECT}/instances/orders-main/databases/orders`,
        authenticationInfo: { principalEmail: pick(ROBOTS) }, requestMetadata: { callerIp: `10.8.1.${int(2, 250)}`, callerSuppliedUserAgent: 'grpc-go/1.74.2' },
        authorizationInfo: [{ resource: `projects/${PROJECT}`, permission: gcs ? 'storage.objects.get' : 'spanner.databases.write', granted: true }], status: {},
      };
      return [e];
    }
    if (r < 0.8) {
      const slow = inIncident && chance(0.7);
      const e = base(t, slow ? 'WARNING' : 'INFO', 'spanner.googleapis.com%2Fquery_stats', { type: 'spanner_instance', labels: { project_id: PROJECT, instance_id: 'orders-main', location: REGION, instance_config: 'regional-' + REGION } });
      e.jsonPayload = slow ? { message: 'Lock wait on Orders is longer than 5 s', table: 'Orders', lock_mode: 'WriterShared', wait_ms: int(5000, 9800), blocking_transaction: 'tx_' + hex(12) } : { message: 'Query statistics', fingerprint: hex(16), avg_latency_ms: int(2, 40), rows_scanned: int(1, 9000) };
      return [e];
    }
    if (r < 0.93) return [appLog('payments-worker', t, chance(0.03) ? 'WARNING' : 'DEBUG', pick(['Polling subscription payments-capture', 'Heartbeat ok', `Provider paywise answered in ${int(90, 800)} ms`, 'Retrying capture after a provider timeout']))];
    if (r < 0.985) {
      const e = base(t, 'INFO', 'run.googleapis.com%2Fstdout', { type: 'cloud_run_job', labels: { project_id: PROJECT, location: REGION, job_name: 'email-sender' } });
      e.labels = { 'run.googleapis.com/execution_name': 'email-sender-' + hex(5), 'run.googleapis.com/task_index': '0' };
      e.jsonPayload = { message: `Sent ${int(1, 400)} order confirmations`, queue: 'order-confirmations', failed: chance(0.05) ? int(1, 4) : 0 };
      return [e];
    }
    const who = pick(PEOPLE);
    const e = base(t, 'NOTICE', 'cloudaudit.googleapis.com%2Factivity', { type: 'service_account', labels: { project_id: PROJECT, email_id: pick(ROBOTS), unique_id: String(int(1e9, 9e9)) + String(int(1e9, 9e9)) } });
    e.protoPayload = { '@type': 'type.googleapis.com/google.cloud.audit.AuditLog', serviceName: 'iam.googleapis.com', methodName: pick(['google.iam.admin.v1.CreateServiceAccountKey', 'SetIamPolicy', 'google.iam.admin.v1.DisableServiceAccountKey']), resourceName: `projects/${PROJECT}/serviceAccounts/${e.resource.labels.email_id}`, authenticationInfo: { principalEmail: who }, requestMetadata: { callerIp: ip(), callerSuppliedUserAgent: 'google-cloud-sdk gcloud/548.0.0' }, status: {} };
    return [e];
  }

  // How busy each hour of the day is, so the histogram has a shape.
  function weight(t) {
    const h = new Date(t).getUTCHours() + new Date(t).getUTCMinutes() / 60;
    return 0.25 + 0.75 * Math.max(0, Math.sin(((h - 5) / 17) * Math.PI));
  }
  const TARGET = 100000;
  let guard = 0;
  while (entries.length < TARGET && guard++ < 400000) {
    const t = START + Math.floor(rnd() * DAY);
    if (rnd() > weight(t)) continue;
    const made = chance(0.42) ? webRequest(t) : background(t);
    for (const e of made) if (e._t <= NOW) entries.push(e);
  }
  // The change that started the trouble.
  {
    const e = base(DEPLOY_AT, 'NOTICE', 'cloudaudit.googleapis.com%2Factivity', runResource('checkout-api', DEPLOY_AT));
    e.protoPayload = { '@type': 'type.googleapis.com/google.cloud.audit.AuditLog', serviceName: 'run.googleapis.com', methodName: 'google.cloud.run.v2.Services.UpdateService', resourceName: `projects/${PROJECT}/locations/${REGION}/services/checkout-api`, authenticationInfo: { principalEmail: ROBOTS[0] }, requestMetadata: { callerIp: '198.51.100.24', callerSuppliedUserAgent: 'google-cloud-sdk gcloud/548.0.0 command/gcloud.run.deploy' }, request: { '@type': 'type.googleapis.com/google.cloud.run.v2.UpdateServiceRequest', service: { template: { revision: NEW_REV, containers: [{ image: 'europe-west1-docker.pkg.dev/northwind-prod-4481/apps/checkout-api:2026.12.28-3' }] } } }, status: {} };
    entries.push(e);
    const ready = appLog('checkout-api', DEPLOY_AT + 21000, 'INFO', `Ready condition status changed to True for Revision ${NEW_REV}.`, null, 'run.googleapis.com%2Fvarlog%2Fsystem');
    entries.push(ready);
  }
  entries.sort((a, b) => a._t - b._t);

  // One short line for the list, and one lowercase string for the search.
  function message(e) {
    if (e.textPayload) return e.textPayload;
    if (e.jsonPayload && e.jsonPayload.message) return e.jsonPayload.message;
    if (e.protoPayload) return `${e.protoPayload.methodName}  by ${(e.protoPayload.authenticationInfo || {}).principalEmail || 'unknown'}`;
    if (e.httpRequest) return `${e.httpRequest.requestMethod} ${e.httpRequest.status} ${e.httpRequest.requestUrl.replace(/^https?:\/\/[^/]+/, '')}  ${Math.round(parseFloat(e.httpRequest.latency) * 1000)} ms`;
    return JSON.stringify(e.jsonPayload || {});
  }
  function source(e) {
    const l = e.resource.labels;
    return l.service_name || l.job_name || l.container_name || l.url_map_name || l.instance_id || l.bucket_name || l.email_id || e.resource.type;
  }
  const RANK = Object.fromEntries(SEVERITIES.map((s, i) => [s, i * 100]));
  for (const e of entries) {
    e._m = message(e);
    e._src = source(e);
    e._sev = RANK[e.severity];
    const p = e.protoPayload, j = e.jsonPayload, h = e.httpRequest;
    e._s = [e._m, e._src, e.severity, e.logName, e.resource.type, e.insertId, e.trace || '', h ? h.requestUrl + ' ' + h.status + ' ' + h.userAgent + ' ' + h.remoteIp : '', p ? p.resourceName + ' ' + p.serviceName : '', j ? [j.order_id, j.user_id, j.error, j.sku, j.table, j.stack_trace].filter(Boolean).join(' ') : '', Object.values(e.resource.labels).join(' ')].join(' ').toLowerCase();
  }

  // Lines that arrive while the live view is on.
  function live(t) {
    const made = chance(0.5) ? webRequest(t) : background(t);
    for (const e of made) { e._m = message(e); e._src = source(e); e._sev = RANK[e.severity]; e._s = (e._m + ' ' + e._src + ' ' + e.severity + ' ' + e.logName + ' ' + (e.trace || '')).toLowerCase(); }
    return made;
  }

  window.LOGS = { PROJECT, NOW, START, INCIDENT, DEPLOY_AT, SEVERITIES, RANK, entries, live, message, source };
})();
