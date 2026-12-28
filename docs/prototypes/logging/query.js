// Google's Logging query language: read it, run it against an entry, and turn simple
// queries into chips and back. A pasted Google query must work unchanged.
(function (root) {
  'use strict';
  const SEVERITY = { DEFAULT: 0, DEBUG: 100, INFO: 200, NOTICE: 300, WARNING: 400, ERROR: 500, CRITICAL: 600, ALERT: 700, EMERGENCY: 800 };
  const OPS = ['>=', '<=', '!=', '=~', '!~', '=', ':', '>', '<'];
  const FUNCTIONS = ['SEARCH', 'ip_in_net', 'log_id', 'source', 'sample', 'cast', 'REGEXP_EXTRACT', 'TIME_ZONE'];

  class QueryError extends Error {
    constructor(message, at) { super(message); this.at = at; }
  }

  // ---- words ------------------------------------------------------------------------------
  function tokens(text) {
    const out = [];
    let i = 0;
    const n = text.length;
    const boundary = () => out.length === 0 || ['(', 'op', 'and', 'or', 'not', ','].includes(out[out.length - 1].kind) || /\s/.test(text[i - 1] || ' ');
    while (i < n) {
      const c = text[i];
      if (/\s/.test(c)) { i++; continue; }
      if (c === '-' && text[i + 1] === '-' && boundary()) { while (i < n && text[i] !== '\n') i++; continue; }
      if (c === '(' || c === ')' || c === ',') { out.push({ kind: c, at: i }); i++; continue; }
      if (c === '"' || c === "'") {
        let j = i + 1, s = '';
        while (j < n && text[j] !== c) {
          if (text[j] === '\\' && j + 1 < n) { const e = text[j + 1]; s += e === 'n' ? '\n' : e === 't' ? '\t' : e === '"' || e === "'" || e === '\\' ? e : '\\' + e; j += 2; } else s += text[j++];
        }
        if (j >= n) throw new QueryError('A quote is opened here and never closed.', i);
        out.push({ kind: 'string', value: s, at: i, end: j + 1 });
        i = j + 1; continue;
      }
      const op = OPS.find((o) => text.startsWith(o, i));
      if (op) {
        // Google's own samples break "=~" over two lines in places. Read it as it is meant.
        const m = (op === '=' || op === '!=') && /^\s+~\s*"/.exec(text.slice(i + op.length));
        if (m) { out.push({ kind: 'op', value: op === '=' ? '=~' : '!~', at: i }); i += op.length + m[0].length - 1; continue; }
        out.push({ kind: 'op', value: op, at: i }); i += op.length; continue;
      }
      if (c === '-' && boundary() && text[i + 1] && !/[\s\d]/.test(text[i + 1])) { out.push({ kind: 'not', at: i }); i++; continue; }
      let j = i;
      while (j < n && !/[\s(),"']/.test(text[j]) && !OPS.some((o) => text.startsWith(o, j))) j++;
      // A quoted part inside a name, as in labels."compute.googleapis.com/resource_name"
      while (text[j] === '"' && text[j - 1] === '.') {
        let close = j + 1;
        while (close < n && text[close] !== '"') close += text[close] === '\\' ? 2 : 1;
        if (close >= n) close = -1;
        if (close < 0) throw new QueryError('A quote is opened here and never closed.', j);
        j = close + 1;
        while (j < n && !/[\s(),"']/.test(text[j]) && !OPS.some((o) => text.startsWith(o, j))) j++;
      }
      if (j === i) throw new QueryError(`"${c}" can't stand here.`, i);
      const word = text.slice(i, j);
      const kind = word === 'AND' ? 'and' : word === 'OR' ? 'or' : word === 'NOT' ? 'not' : 'word';
      out.push({ kind, value: word, at: i, end: j });
      i = j;
    }
    return out;
  }

  // ---- structure ---------------------------------------------------------------------------
  // In Google's language NOT binds first, then OR, then AND. Words side by side mean AND.
  function parse(text) {
    const t = tokens(text);
    let p = 0;
    const peek = () => t[p];
    const next = () => t[p++];
    const end = text.length;

    function and() {
      const parts = [or()];
      while (p < t.length && peek().kind !== ')' && peek().kind !== ',') {
        if (peek().kind === 'and') { next(); if (p >= t.length) throw new QueryError('Something must follow AND.', end); }
        parts.push(or());
      }
      return parts.length === 1 ? parts[0] : { type: 'and', parts };
    }
    function or() {
      const parts = [unary()];
      while (p < t.length && peek().kind === 'or') { next(); if (p >= t.length) throw new QueryError('Something must follow OR.', end); parts.push(unary()); }
      return parts.length === 1 ? parts[0] : { type: 'or', parts };
    }
    function unary() {
      const k = peek();
      if (!k) throw new QueryError('The query stops too early.', end);
      if (k.kind === 'not') { next(); if (p >= t.length) throw new QueryError('Something must follow NOT.', end); return { type: 'not', part: unary() }; }
      return primary();
    }
    function primary() {
      const k = next();
      if (k.kind === '(') {
        const inner = and();
        if (!peek() || peek().kind !== ')') throw new QueryError('This bracket is never closed.', k.at);
        next();
        return { type: 'group', part: inner };
      }
      if (k.kind === 'word' && peek() && peek().kind === '(' && FUNCTIONS.map((f) => f.toLowerCase()).includes(k.value.toLowerCase())) {
        const call = (name) => {
          next();
          const args = [];
          while (peek() && peek().kind !== ')') {
            const a = next();
            if (a.kind === ',') continue;
            if (a.kind !== 'word' && a.kind !== 'string') throw new QueryError(`${name.value}() takes names and quoted text.`, a.at);
            if (a.kind === 'word' && peek() && peek().kind === '(') args.push({ fn: call(a) }); else args.push({ quoted: a.kind === 'string', value: a.value });
          }
          if (!peek()) throw new QueryError(`${name.value}( is never closed.`, name.at);
          next();
          return { type: 'fn', name: name.value, args };
        };
        const fn = call(k);
        if (peek() && peek().kind === 'op') { const op = next().value; return { type: 'cmp', fn, path: k.value + '()', op, value: value() }; }
        return fn;
      }
      if (k.kind === 'word' || k.kind === 'string') {
        if (peek() && peek().kind === 'op' && k.kind === 'word') {
          const op = next().value;
          if (!peek()) throw new QueryError(`A value must follow ${k.value}${op}`, end);
          return { type: 'cmp', path: k.value, op, value: value() };
        }
        return { type: 'text', value: k.value, quoted: k.kind === 'string' };
      }
      if (k.kind === 'op') throw new QueryError(`A field name must stand before "${k.value}".`, k.at);
      if (k.kind === ')') throw new QueryError('This bracket closes nothing.', k.at);
      throw new QueryError(`"${k.value || k.kind}" can't stand here.`, k.at);
    }
    // A value, or several in brackets: severity=(ERROR OR CRITICAL)
    function value() {
      const k = next();
      if (k.kind === 'word' || k.kind === 'string') return { quoted: k.kind === 'string', value: k.value };
      if (k.kind === 'not') { const v = value(); return { not: v }; }
      if (k.kind === '(') {
        const list = valueAnd();
        if (!peek() || peek().kind !== ')') throw new QueryError('This bracket is never closed.', k.at);
        next();
        return list;
      }
      throw new QueryError('A value must stand here.', k.at);
    }
    function valueAnd() {
      const parts = [valueOr()];
      while (peek() && peek().kind !== ')') { if (peek().kind === 'and') next(); parts.push(valueOr()); }
      return parts.length === 1 ? parts[0] : { all: parts };
    }
    function valueOr() {
      const parts = [valueOne()];
      while (peek() && peek().kind === 'or') { next(); parts.push(valueOne()); }
      return parts.length === 1 ? parts[0] : { any: parts };
    }
    function valueOne() {
      const k = peek();
      if (!k) throw new QueryError('A value must stand here.', end);
      if (k.kind === 'not') { next(); return { not: valueOne() }; }
      return value();
    }

    if (t.length === 0) return { type: 'all' };
    const tree = and();
    if (p < t.length) throw new QueryError(t[p].kind === ')' ? 'This bracket closes nothing.' : `"${t[p].value || t[p].kind}" can't stand here.`, t[p].at);
    return tree;
  }

  // ---- reading a field ---------------------------------------------------------------------
  function segments(path) {
    const out = [];
    let cur = '', i = 0;
    while (i < path.length) {
      const c = path[i];
      if (c === '"') { const j = path.indexOf('"', i + 1); cur += path.slice(i + 1, j); i = j + 1; continue; }
      if (c === '.') { out.push(cur); cur = ''; i++; continue; }
      cur += c; i++;
    }
    out.push(cur);
    return out;
  }
  const pathCache = new Map();
  function read(entry, path) {
    let segs = pathCache.get(path);
    if (!segs) { segs = segments(path); pathCache.set(path, segs); }
    let v = entry;
    for (const s of segs) {
      if (v == null) return undefined;
      if (Array.isArray(v)) { v = v.map((x) => (x == null ? undefined : x[s])).filter((x) => x !== undefined); if (!v.length) return undefined; continue; }
      v = v[s];
    }
    return v;
  }
  const DURATION = /^(-?\d+(?:\.\d+)?)(ns|us|ms|s|m|h)?$/;
  const UNIT = { ns: 1e-9, us: 1e-6, ms: 1e-3, s: 1, m: 60, h: 3600 };
  function number(x) {
    if (typeof x === 'number') return x;
    const m = DURATION.exec(String(x));
    return m ? parseFloat(m[1]) * (m[2] ? UNIT[m[2]] : 1) : NaN;
  }
  function time(x) { const t = Date.parse(x); return Number.isNaN(t) ? NaN : t; }

  function compareOne(path, op, field, want) {
    if (want.not) return !compareOne(path, op, field, want.not);
    if (want.any) return want.any.some((w) => compareOne(path, op, field, w));
    if (want.all) return want.all.every((w) => compareOne(path, op, field, w));
    const raw = want.value;
    if (field === undefined || field === null) return op === '!=' || op === '!~';
    if (Array.isArray(field)) return op === '!=' || op === '!~' ? field.every((f) => compareOne(path, op, f, want)) : field.some((f) => compareOne(path, op, f, want));
    if (op === ':' && raw === '*' && !want.quoted) return true;
    if (path === 'severity') {
      const a = SEVERITY[String(field).toUpperCase()], b = SEVERITY[String(raw).toUpperCase()];
      if (a !== undefined && b !== undefined) return op === '=' || op === ':' ? a === b : op === '!=' ? a !== b : op === '>' ? a > b : op === '>=' ? a >= b : op === '<' ? a < b : op === '<=' ? a <= b : false;
    }
    if (typeof field === 'object') {
      if (op === ':') return JSON.stringify(field).toLowerCase().includes(String(raw).toLowerCase());
      return op === '!=';
    }
    if (op === '=~' || op === '!~') {
      let re;
      try { re = new RegExp(raw); } catch (e) { throw new QueryError(`The pattern "${raw}" is not valid.`, 0); }
      const hit = re.test(String(field));
      return op === '=~' ? hit : !hit;
    }
    if (op === ':') return String(field).toLowerCase().includes(String(raw).toLowerCase());
    if (path === 'timestamp' || path === 'receiveTimestamp') {
      const a = time(field), b = time(raw);
      if (!Number.isNaN(b)) return op === '=' ? a === b : op === '!=' ? a !== b : op === '>' ? a > b : op === '>=' ? a >= b : op === '<' ? a < b : a <= b;
    }
    if (op === '=' || op === '!=') {
      const same = typeof field === 'number' || typeof field === 'boolean' ? String(field) === String(raw) || number(field) === number(raw) : String(field).toLowerCase() === String(raw).toLowerCase();
      return op === '=' ? same : !same;
    }
    const a = number(field), b = number(raw);
    if (!Number.isNaN(a) && !Number.isNaN(b)) return op === '>' ? a > b : op === '>=' ? a >= b : op === '<' ? a < b : a <= b;
    const sa = String(field), sb = String(raw);
    return op === '>' ? sa > sb : op === '>=' ? sa >= sb : op === '<' ? sa < sb : sa <= sb;
  }

  function ipInNet(address, net) {
    const [base, bits] = String(net).split('/');
    const n = (s) => String(s).split('.').reduce((a, b) => (a << 8) + (parseInt(b, 10) || 0), 0) >>> 0;
    const mask = bits === undefined ? 0xffffffff : bits === '0' ? 0 : (~0 << (32 - parseInt(bits, 10))) >>> 0;
    return ((n(address) & mask) >>> 0) === ((n(base) & mask) >>> 0);
  }

  // ---- running it ---------------------------------------------------------------------------
  // cast(), REGEXP_EXTRACT() and what stands inside them give a value to compare.
  function evaluate(fn, e) {
    const arg = (a) => (a.fn ? evaluate(a.fn, e) : a.quoted ? a.value : read(e, a.value));
    const name = fn.name.toLowerCase(), a = fn.args;
    if (name === 'cast') {
      const v = arg(a[0]); if (v === undefined) return undefined;
      const to = String((a[1] || {}).value || 'STRING').toUpperCase();
      if (to === 'INT64' || to === 'FLOAT64') { const x = Number(v); return Number.isNaN(x) ? undefined : to === 'INT64' ? Math.trunc(x) : x; }
      if (a[0].value === 'timestamp' && a[2] && a[2].fn) {
        try { const d = new Date(e._t !== undefined ? e._t : v); const p = Object.fromEntries(new Intl.DateTimeFormat('en-CA', { timeZone: a[2].fn.args[0].value, year: 'numeric', month: '2-digit', day: '2-digit', hour: '2-digit', minute: '2-digit', second: '2-digit', hourCycle: 'h23' }).formatToParts(d).map((x) => [x.type, x.value])); return `${p.year}-${p.month}-${p.day}T${p.hour}:${p.minute}:${p.second}`; } catch (err) { return String(v); }
      }
      return typeof v === 'object' ? JSON.stringify(v) : String(v);
    }
    if (name === 'regexp_extract') { const v = arg(a[0]); if (v === undefined) return undefined; let m; try { m = new RegExp(a[1].value).exec(String(v)); } catch (err) { return undefined; } return m ? (m[1] !== undefined ? m[1] : m[0]) : undefined; }
    return undefined;
  }
  function compile(tree) {
    switch (tree.type) {
      case 'all': return () => true;
      case 'and': { const f = tree.parts.map(compile); return (e) => { for (const g of f) if (!g(e)) return false; return true; }; }
      case 'or': { const f = tree.parts.map(compile); return (e) => { for (const g of f) if (g(e)) return true; return false; }; }
      case 'not': { const f = compile(tree.part); return (e) => !f(e); }
      case 'group': return compile(tree.part);
      case 'text': { const needle = tree.value.toLowerCase(); return (e) => (e._s !== undefined ? e._s.includes(needle) : JSON.stringify(e).toLowerCase().includes(needle)); }
      case 'cmp': {
        const { path, op, value } = tree;
        if (path === 'timestamp' && !value.any && !value.all && !value.not) {
          const b = time(value.value);
          if (!Number.isNaN(b)) return (e) => { const a = e._t !== undefined ? e._t : time(e.timestamp); return op === '>=' ? a >= b : op === '>' ? a > b : op === '<=' ? a <= b : op === '<' ? a < b : op === '=' ? a === b : a !== b; };
        }
        if (tree.fn) return (e) => compareOne(path, op, evaluate(tree.fn, e), value);
        return (e) => compareOne(path, op, read(e, path), value);
      }
      case 'fn': {
        const name = tree.name.toLowerCase(), a = tree.args;
        if (name === 'search') {
          if (a.length === 1) { const needle = a[0].value.toLowerCase(); return (e) => (e._s !== undefined ? e._s : JSON.stringify(e).toLowerCase()).includes(needle); }
          const needle = (a[1] || { value: '' }).value.toLowerCase();
          return (e) => { const v = read(e, a[0].value); return v !== undefined && (typeof v === 'object' ? JSON.stringify(v) : String(v)).toLowerCase().includes(needle); };
        }
        if (name === 'ip_in_net') return (e) => { const v = read(e, a[0].value); return v !== undefined && ipInNet(v, a[1].value); };
        if (name === 'log_id') { const id = a[0].value; return (e) => { const l = e.logName || ''; return decodeURIComponent(l.slice(l.indexOf('/logs/') + 6)) === id; }; }
        if (name === 'sample') { const share = parseFloat((a[1] || { value: '1' }).value); return (e) => { let h = 0; const s = String(read(e, a[0].value)); for (let i = 0; i < s.length; i++) h = (h * 31 + s.charCodeAt(i)) >>> 0; return h / 4294967296 < share; }; }
        if (name === 'source') return () => true;
        return () => true;
      }
    }
    throw new QueryError('This query can not be run.', 0);
  }

  // ---- chips --------------------------------------------------------------------------------
  // A query that is only conditions joined by AND can be shown as chips. Anything else stays text.
  function quote(v) { return /^[A-Za-z0-9_.\-/:@%+]+$/.test(v) ? v : '"' + String(v).replace(/\\/g, '\\\\').replace(/"/g, '\\"').replace(/\n/g, '\\n') + '"'; }
  function valueText(v) {
    if (v.not) return 'NOT ' + valueText(v.not);
    if (v.any) return '(' + v.any.map(valueText).join(' OR ') + ')';
    if (v.all) return '(' + v.all.map(valueText).join(' AND ') + ')';
    return v.quoted ? '"' + String(v.value).replace(/\\/g, '\\\\').replace(/"/g, '\\"').replace(/\n/g, '\\n') + '"' : v.value;
  }
  function text(tree) {
    switch (tree.type) {
      case 'all': return '';
      case 'and': return tree.parts.map(text).join('\n');
      case 'or': return tree.parts.map(text).join(' OR ');
      case 'not': return (tree.part.type === 'cmp' || tree.part.type === 'text' ? '-' : 'NOT ') + text(tree.part);
      case 'group': return '(' + text(tree.part).replace(/\n/g, ' AND ') + ')';
      case 'text': return tree.quoted ? '"' + tree.value.replace(/"/g, '\\"') + '"' : tree.value;
      case 'cmp': return (tree.fn ? text(tree.fn) : tree.path) + tree.op + valueText(tree.value);
      case 'fn': return tree.name + '(' + tree.args.map((a) => (a.fn ? text(a.fn) : valueText(a))).join(', ') + ')';
    }
    return '';
  }
  function chips(tree) {
    const parts = tree.type === 'all' ? [] : tree.type === 'and' ? tree.parts : [tree];
    const simple = (p) => p.type === 'cmp' || p.type === 'text' || p.type === 'fn' || (p.type === 'not' && (p.part.type === 'cmp' || p.part.type === 'text')) || (p.type === 'or' && p.parts.every((x) => x.type === 'text' || x.type === 'cmp')) || (p.type === 'group' && p.part.type === 'or' && p.part.parts.every((x) => x.type === 'text' || x.type === 'cmp'));
    if (!parts.every(simple)) return null;
    return parts.map((p) => ({ tree: p, text: text(p) }));
  }
  const cmp = (path, op, value) => ({ type: 'cmp', path, op, value: { quoted: !/^[A-Z_]+$/.test(String(value)) && typeof value !== 'number', value: String(value) } });

  const api = { parse, compile, text, chips, cmp, quote, read, tokens, QueryError, SEVERITY };
  if (typeof module !== 'undefined' && module.exports) module.exports = api; else root.LQL = api;
})(typeof window !== 'undefined' ? window : globalThis);
