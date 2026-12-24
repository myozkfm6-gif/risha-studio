import json,zipfile,subprocess,os
ROOT=os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))));T_=os.environ.get('CARGO_TARGET_DIR',ROOT+'/native/target')
R=T_+'/release/risha';X=ROOT+'/app/src/main/assets/examples/'
def load(p):
  return json.loads(zipfile.ZipFile(p).read('document/document.json'))
def save(d,p):
  with zipfile.ZipFile(p,'w',zipfile.ZIP_DEFLATED) as z:
    z.writestr('manifest.json',json.dumps(dict(format='risha',schema=d['schema'],app_version='1',name=d['name'],width=d['width'],height=d['height'],fps=d['fps'],frames=d['frames'],assets=0)))
    z.writestr('document/document.json',json.dumps(d,ensure_ascii=False));z.writestr('journal/README.txt','')
def png(p,o,f=0,s=.4):
  r=subprocess.run([R,'png',p,o,'--frame',str(f),'--scale',str(s)],capture_output=True,text=True)
  if r.returncode: print(r.stderr[:300])
def track(d,tid,ch,keys,typ='bone',interp='linear'):
  d['tracks']=[t for t in d['tracks'] if not(t['channel']==ch and t['target'].get('id')==tid and t['target']['type']==typ)]
  d['tracks'].append({'channel':ch,'target':{'id':tid,'type':typ},'keys':[{'frame':float(f),'value':float(v),'interp':{'kind':interp}} for f,v in keys]})
