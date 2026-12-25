import json
d=json.load(open('docs/tools.json'))['tools']
L=[]
for k,t in d.items():
    o=[b for b in t['behaviours'] if not b['passes']]
    n=len(t['behaviours'])
    L.append(f"### {t['title']}: {n-len(o)} of {n} recorded as passing\n")
    L.append("Nothing open.\n" if not o else "\n".join(f"- {b['id']} {b['text']}" for b in o)+"\n")
s=open('docs/HANDOVER.md').read()
a,b='<!-- open -->','<!-- /open -->'
s=s[:s.index(a)+len(a)]+"\n\n"+"\n".join(L)+"\n"+s[s.index(b):]
open('docs/HANDOVER.md','w').write(s)
