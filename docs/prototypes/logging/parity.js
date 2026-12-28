const fs=require('fs');const P='~/Development/personal/gcloud-ui/docs/prototypes/logging/';
global.window={};require(P+'data.js');const LOGS=global.window.LOGS;const LQL=require(P+'query.js');
const md=fs.readFileSync(process.argv[2],'utf8');
const a=md.indexOf('## 7. Sample'),b=md.indexOf('\n## 8');const sec=md.slice(a,b<0?undefined:b);
const iB=sec.indexOf('### 7B');const A=sec.slice(0,iB),B=sec.slice(iB);
const qs=[];
for(const blk of A.match(/```\n[\s\S]*?```/g)||[]){let cur=null;for(const line of blk.slice(4,-3).split('\n')){const m=/^([A-Z]\d+[a-z]?)\s{1,4}(.*)$/.exec(line);if(m){cur={id:m[1],q:m[2]};qs.push(cur);}else if(cur&&line.trim())cur.q+='\n'+line.replace(/^\s{5}/,'');}}
let n=0;const re=/(?:^|\n)(\d+)\. [^\n]*\n\n```\n([\s\S]*?)```/g;let m;while((m=re.exec(B))){qs.push({id:'B'+m[1],q:m[2].replace(/\n$/,'')});n++;}
const sample=[];for(let i=0;i<LOGS.entries.length;i+=997)sample.push(LOGS.entries[i]);
let ok=0;const bad=[];
for(const {id,q} of qs){try{const t=LQL.parse(q);const f=LQL.compile(t);for(const e of sample)f(e);const again=LQL.parse(LQL.text(t));const g=LQL.compile(again);for(const e of sample)if(f(e)!==g(e))throw new Error('round trip differs');ok++;}catch(e){bad.push(id+' | '+e.message+' | '+q.replace(/\n/g,' ⏎ ').slice(0,150));}}
console.log('queries',qs.length,'A',qs.length-n,'B',n,'ok',ok,'bad',bad.length);console.log(bad.join('\n'));
