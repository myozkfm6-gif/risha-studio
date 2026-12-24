from rl import *
OFF={'T':100000,'G':200000}
def remap(o,off,ids):
  # ids: every id of the source doc
  if isinstance(o,dict):
    r={}
    for k,v in o.items():
      if k in('id','b0','b1','b2','b3','bone','parent','target','source','chain','clip','symbol_of','b','pb','nb') and isinstance(v,int) and not isinstance(v,bool) and v in ids: r[k]=v+off
      elif k in('clip_add','clip_sub','layers','bones') and isinstance(v,list) and v and all(isinstance(x,int) for x in v): r[k]=[x+off if x in ids else x for x in v]
      elif k in ('points','at'): r[k]=v
      else: r[k]=remap(v,off,ids)
    return r
  if isinstance(o,list): return [remap(x,off,ids) for x in o]
  return o
def collect(o,s):
  if isinstance(o,dict):
    if isinstance(o.get('id'),int): s.add(o['id'])
    for k,v in o.items():
      if k not in('points','skin'): collect(v,s)
  elif isinstance(o,list):
    for x in o: collect(x,s)
def bone(i,name,x=0,y=0): return {"color":0,"id":i,"length":40.0,"limit":None,"name":name,"parent":None,"rot":0.0,"sx":1.0,"sy":1.0,"x":x,"y":y,"locked":False,"hidden":False}
def add(out,p,key,drop,name):
  d=load(p);off=OFF[key]
  d['layers']=[l for l in d['layers'] if l['name'] not in drop]
  ids=set();collect({k:d[k] for k in('layers','bones','fx','ik_chains','switches') if k in d},ids)
  keep={k:d.get(k,[]) for k in('layers','bones','fx','ik_chains','switches','smart_bones','tracks')}
  print(key,'smart sample',json.dumps(d['smart_bones'][0]['samples'][1])[:300]) if 0 else None
  sm=keep.pop('smart_bones');k=remap(keep,off,ids);w=off+90000
  k['smart_bones']=[dict(b,bone=b['bone']+off,samples=[{q:(v if q=='t' else [[e[0]+off,e[1]] for e in v]) for q,v in t.items()} for t in b['samples']]) for b in sm]
  for b in k['bones']:
    if b['parent'] is None: b['parent']=w
  for l in k['layers']: l['group']=name
  out['bones'].append(bone(w,name));
  for x in k: out.setdefault(x,[]).extend(k[x])
  return w
if __name__=='__main__':
  d=load(X+'set_moho_tony.risha')
  for s in d['smart_bones'][2:3]:print(s['samples'][1].keys(),json.dumps(s['samples'][1])[:600])
  d=load(X+'set_moho_traveling_girl.risha');s=d['smart_bones'][4];print(json.dumps(s['samples'][1])[:600]);print(json.dumps(d['switches'][0])[:400])
