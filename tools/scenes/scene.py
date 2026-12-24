from pose import *
from park import park,ell
import math,sys,numpy as np
from scipy.optimize import minimize
F=330;BEND=-1.0;W=T_+'/release/worlds'
o=base();B=rest(o);o['frames']=F
g,back=park(F)
GS,TS=.62,.74;GY,TY=958,952
def worlds(fr):
  save(o,'w.risha');r=json.loads(subprocess.run([W,'w.risha',','.join(map(str,fr))],capture_output=True,text=True).stdout)
  return {f:r[str(f)] for f in fr}
def ks(b,ch,keys,interp='ease'): K(o,B,b,ch,keys,interp)
# ---------- bind fixes on the girl (rigid boots, clean dress) ----------
def bind(layer,bones):
  l=next(l for l in o['layers'] if l['id']==G+layer)
  for c in l['cells']:
    for s in c['strokes']: s['joints']=None; s['skin']=[dict(b0=G+bones[0],b1=0,w0=1.0,w1=0.0) for _ in s['points']]
for l,b in((8352,6),(135,16),(133,70),(5940,64),(5684,64),(5945,64),(5281,51),(4584,51),(5482,51)): bind(l,[b])
# notice layer of the original artist stays in the file, hidden from the picture
for l in o['layers']:
  if l['id']==G+13906: l['visible']=False; l['name']='تنبيه الرسام الأصلي: ممنوع الاستخدام التجاري'
o['meta']['license']='البنت المسافرة: الرسام الأصلي كاتب «ممنوع الاستخدام التجاري» (Commercial use is forbidden)'
# ---------- gait ----------
class Gait:
  def __init__(s,segs): s.segs=segs  # (f0,framesPerStep,[a0..aN],dir)
  def at(s,f):
    pos=0;res=None
    for f0,n,a,d in s.segs:
      N=len(a)-1;tot=lambda u:sum((a[k]+a[k+1])*min(max(u-k,0),1) for k in range(N))
      if f>=f0+n*N: pos+=d*tot(N);continue
      if f<=f0: break
      u=(f-f0)/n
      if d<0: u=N-u; pos-=tot(N); pos+=tot(u)
      else: pos+=tot(u)
      k=min(int(u),N-1);e=u-k;res=(k,e,a[k],a[k+1]);break
    return pos,res
def legs(res):
  "forward reach, lift(0..1), swing flag, phase for legs 0,1"
  if not res: return [(0,0,0,0)]*2
  k,e,a,b=res;st=a*(1-e)-b*e;ee=.5-.5*math.cos(math.pi*e);sw=-a*(1-ee)+b*ee
  amp=min(1,(a+b)/2*1.6);out=[None,None]
  out[k%2]=(st,0,0,e);out[1-k%2]=(sw,math.sin(math.pi*e)*amp,1,e);return out
GL,TL=334,466
ga,ta=.353*GL,.25*TL
walkG=(0,16,[0]+[1]*6+[0],1)
gG=Gait([walkG,(178,11,[0,.5,0],1),(262,12,[0,.5,0],-1)]);gT=Gait([walkG,(178,11,[0,.4,0],1),(262,12,[0,.4,0],-1)])
gx0,tx0=802-12*ga*GS,1088+12*ta*TS
fr=list(range(0,F));gk={};tk={}
def put(D,b,ch,f,v): D.setdefault((b,ch),[]).append((f,v))
D={}
for f in fr:
  p,r=gG.at(f);x=gx0+p*ga*GS
  put(D,G+90000,'x',f,x+GS*960)
  L=legs(r);stl=[l for l in L if not l[2]][0];th=math.asin(stl[0]*ga/GL)
  put(D,G+72,'y',f,GL*(1-math.cos(th)))
  for i,(t,s,ft,ext) in enumerate(((44,45,51,73),(57,58,64,74))):
    fw,lift,sw,e=L[i];a=math.asin(fw*ga/GL)+.30*lift;kn=.78*lift;ph=-(a-kn)-(.3*math.sin(2*math.pi*e)*lift if sw else 0)
    put(D,G+t,'rot',f,a);put(D,G+s,'rot',f,-kn);put(D,G+ft,'rot',f,ph)
  p,r=gT.at(f);x=tx0-p*ta*TS;put(D,T+90000,'x',f,x-TS*920)
  L=legs(r);stl=[l for l in L if not l[2]][0]
  q=lambda a,b: (lambda t:t*t*(3-2*t))(min(1,max(0,(f-a)/(b-a))))
  put(D,T+2,'y',f,TL*(1-math.cos(math.asin(stl[0]*ta/TL)))+4+16*q(184,206)*(1-q(256,278)))
  for i,t in enumerate((38,39)):
    fw,lift,sw,e=L[i];put(D,T+t,'x',f,-fw*ta);put(D,T+t,'y',f,-52*lift)
    D.setdefault('pitch%d'%i,{})[f]=(-.35*math.sin(2*math.pi*e)*lift if sw else 0)
pit=[D.pop('pitch0'),D.pop('pitch1')]
for (b,ch),v in D.items():
  if b in(G+90000,T+90000): track(o,b,ch,v)
  else: ks(b,ch,v,'linear')
for w,s,fl,ay,y in((G+90000,GS,-1,1021,GY),(T+90000,TS,1,1015,TY)):
  track(o,w,'sx',[(0,s*fl)]);track(o,w,'sy',[(0,s)]);track(o,w,'y',[(0,y-s*ay)])
track(o,G+64,'sx',[(0,-1)]);track(o,G+74,'sx',[(0,-1)])
# ---------- turns ----------
for b,v in((80,-.785),(87,-.785),(99,-1.57)): ks(G+b,'rot',[(0,v)])
for b,v in((27,-.8),(29,-1.1),(32,-1.3),(30,-1.5),(31,-1.5)): ks(T+b,'rot',[(0,v)])
# ---------- body acting ----------
ks(G+16,'rot',[(0,-.035),(112,-.03),(126,-.05),(172,-.04),(184,-.07),(204,-.11),(256,-.11),(272,-.02),(290,0),(F,0)])
ks(G+4,'rot',[(0,0),(56,.03),(112,0),(126,.04),(140,.0),(156,.05),(172,.02),(204,.10),(230,.13),(256,.10),(280,0),(300,.05),(315,-.02),(F,.02)])
ks(T+3,'rot',[(0,-.03),(112,-.02),(128,-.07),(172,-.05),(186,-.08),(206,-.25),(256,-.25),(278,-.02),(F,0)])
ks(T+5,'rot',[(0,0),(56,.03),(112,-.03),(128,-.08),(172,-.05),(206,.0),(256,.0),(282,-.04),(296,-.12),(306,-.03),(316,-.10),(F,-.04)])
def blink(b,v,at): 
  k=[(0,0)]
  for a in at: k+=[(a-3,0),(a,v),(a+1,v),(a+4,0)]
  ks(b,'rot',k,'linear')
ks(T+33,'rot',sorted([(0,0),(202,0),(210,-1.57),(252,-1.57),(260,0)]+[(a+d,v) for a in(40,96,150,292,316) for d,v in((-3,0),(0,-1.57),(1,-1.57),(4,0))]),'linear')
k=[(0,0)]
for a in(30,84,118,160,300): k+=[(a-3,0),(a,-.5),(a+1,-.5),(a+4,0)]
k+=[(200,0),(208,-.5),(254,-.5),(262,0)];ks(G+83,'rot',sorted(k),'linear')
for b,v in((37,-5.14),(35,-.23),(21,.21),(24,.33)): ks(T+b,'rot',[(0,0),(108,0),(118,v),(320,v),(F,v)]) if b!=37 else track(o,T+b,'rot',[(0,B[T+37]['rot']-6.283),(110,B[T+37]['rot']-6.283),(111,B[T+37]['rot']+v),(F,B[T+37]['rot']+v)],interp='step')
# hands
hs=lambda b,k: track(o,T+b,'rot',[(f,B[T+b]['rot']-6.283+.349*v) for f,v in k],interp='step')
hs(48,[(0,8)]);hs(50,[(0,8)])
gh=lambda b,s,k: track(o,G+b,'rot',[(f,B[G+b]['rot']+s*.1047*v) for f,v in k],interp='step')
gh(102,-1,[(0,0),(118,3),(131,2),(174,3),(206,2),(258,0)]);gh(101,1,[(0,0)])
# ---------- arms: swing while walking ----------
sw=lambda f,ph: math.cos(math.pi*f/16)*min(1,f/16,max(0,7-f/16))*ph
armk={};
rng=list(range(0,113,2))
for f in rng:
  armk.setdefault(G+38,[]).append((f,sw(f,-.38)));armk.setdefault(G+75,[]).append((f,sw(f,.38)))
  armk.setdefault(T+11,[]).append((f,.08+sw(f,-.26)));armk.setdefault(T+8,[]).append((f,sw(f,.26)))
  e=min(1,f/16,max(0,7-f/16))
  for b in(G+40,G+76): armk.setdefault(b,[]).append((f,.25*e))
  for b in(T+12,T+9): armk.setdefault(b,[]).append((f,.15+.2*e))
def flush():
  for b,v in armk.items(): ks(b,'rot',sorted(v),'ease' if False else 'linear')
flush()
# feet of Tony flat
wd=worlds(fr[::1])
for ft,i in((19,0),(17,1)):
  ang=lambda f: math.atan2(wd[f][str(T+ft)][1],wd[f][str(T+ft)][0]);a0=ang(120)
  ks(T+ft,'rot',[(f,-math.remainder(ang(f)-a0,2*math.pi)+pit[i][f]) for f in fr],'linear')
# ---------- IK for arms ----------
def M(a): return np.array([[a[0],a[2],a[4]],[a[1],a[3],a[5]],[0,0,1.]])
def loc(b,r): 
  q=B[b];c,s=math.cos(q['rot']+r),math.sin(q['rot']+r);return np.array([[c,-s,q['x']],[s,c,q['y']],[0,0,1.]])
CH={'Gn':([75,76,78],G,24,34),'Gf':([38,40,42],G,23,34),'Tf':([11,41,12,13],T,7,48),'Tn':([8,40,9,10],T,6,48)}
V0={G+75:0,G+76:0,G+38:0,G+40:0,T+11:.08,T+12:.15,T+8:0,T+9:.15}
def solve(name,wf,tx,ty,hand,guess):
  bs,off,par,ln=CH[name];P=M(wf[str(off+par)])
  # real local matrices (smart-bone offsets included)
  Ls=[];prev=P
  for b in bs: w=M(wf[str(off+b)]);Ls.append(np.linalg.inv(prev)@w);prev=w
  def rl_(j,b,r):
    d=r-V0.get(off+b,0);c,s=math.cos(d),math.sin(d);L=Ls[j];R=np.array([[c,-s,0],[s,c,0],[0,0,1.]]);return L@R
  i2=1 if len(bs)==3 else 2
  def fk(r,h=0):
    m=P
    for j,b in enumerate(bs): m=m@rl_(j,b,r[0] if j==0 else r[1] if j==i2 else h if j==len(bs)-1 else 0)
    return m
  def cost(r):
    m=fk(r);return (m[0,2]-tx)**2+(m[1,2]-ty)**2+ .5*((r[0]-guess[0])**2+(r[1]-guess[1])**2)
  r=minimize(cost,guess,method='Nelder-Mead',options=dict(xatol=1e-4,fatol=1e-3,maxiter=900)).x
  h=0
  if hand is not None:
    # hand pointing direction in world degrees
    best=min(np.linspace(-1.3,1.3,105),key=lambda h:abs(math.remainder(math.atan2(*(lambda m:(m[1,0],m[0,0]))(fk(r,h)))-math.radians(hand),2*math.pi)));h=float(best)
  m=fk(r,h);e=math.hypot(m[0,2]-tx,m[1,2]-ty)
  return r,h,e
# timeline of wrist targets: frame -> (name,x,y,handAngle,guess)
pl=[];HX,HY=936,612
def shake(f): return HY-(20*math.sin((f-134)/12*2*math.pi)) if 134<=f<=170 else HY
for f in [126]+list(range(130,173,2)):
  y=shake(f);lead=0 if f>=130 else 1
  pl.append((f,'Gn',HX-25-10*lead,y+3+8*lead,2,(.9,.6)));pl.append((f,'Tf',HX+33+12*lead,y-2-4*lead,176,(.4,.8)))
REL=[(112,0),(282,0),(F-1,0)]
hug=[(206,0),(214,1),(220,0),(228,1),(234,0),(242,1),(248,0),(256,0)]
gx=lambda f: gx0+gG.at(f)[0]*ga*GS
tx=lambda f: tx0-gT.at(f)[0]*ta*TS
for f,q in((184,0),(194,1)):
  pl.append((f,'Gn',gx(f)+92,640-q*6,-12,(1.2,.3)));pl.append((f,'Tn',tx(f)-105-q*45,575+q*20,190,(1.0,.6)));pl.append((f,'Tf',tx(f)-150,585,185,(1.1,.4)))
for f,p in hug:
  pl.append((f,'Tn',gx(f)+50+p*4,632-p*9,200,(.75,.35)));pl.append((f,'Gn',tx(f)-22-p*3,618,-8,(1.4,.3)));pl.append((f,'Tf',gx(f)+45,640,185,(.9,.7)))
wd=worlds(sorted({p[0] for p in pl}))
hk={};errs=[]
for f,n,x,y,h,gs in pl:
  r,hh,e=solve(n,wd[f],x,y,h,gs);bs,off,_,_=CH[n];i2=1 if len(bs)==3 else 2
  armk[off+bs[0]].append((f,r[0]));armk[off+bs[i2]].append((f,r[1]));hk.setdefault(off+bs[-1],[(0,0),(112,0),(282,0)]).append((f,hh))
  errs.append((round(e,1),f,n))
print('worst reach errors',sorted(errs)[-8:])
for b,(v0,v1) in {G+75:(0,0),G+76:(.05,.05),T+11:(.08,.08),T+12:(.15,.15),T+8:(0,0),T+9:(.15,.15),G+38:(0,0),G+40:(.05,.05)}.items():
  armk[b]+= [(283,v0),(F-1,v1)]
armk[T+8]+=[(174,0)];armk[T+9]+=[(174,.15)]
for b,v in list(armk.items()): 
  v=sorted(dict(v).items());ks(b,'rot',v,'ease')
  t=o['tracks'][-1]
  for q in t['keys']:
    if q['frame']<112: q['interp']={'kind':'linear'}
for b,v in hk.items(): ks(b,'rot',sorted(dict(v).items()),'ease')
# ---------- draw order ----------
near=[l['id'] for l in o['layers'] if T<l['id']<G and (lambda s:s and s<={T+8,T+40,T+9,T+10})({w[k] for c in l['cells'] for s in c['strokes'] for w in (s.get('skin') or []) for k in('b0','b1') if w[k]})]
ix={l['id']:n for n,l in enumerate(o['layers'])}
hd=[l for l in o['layers'] if l['id']>G and l['id']<=G+90000 and any(w['b0'] in(G+4,G+5,G+6) for c in l['cells'] for st in c['strokes'] for w in (st.get('skin') or [])[:1])]
print('first head layer',hd[0]['name'],ix[hd[0]['id']],'last',len(ix))
for n,i in enumerate(near): track(o,i,'z',[(0,0),(190,ix[G+6846]-1.6+n*1e-3-ix[i]),(264,0)],typ='layer',interp='step')
sh=[l for l in o['layers'] if l['id']==G+133][0];o['layers'].remove(sh)
g.layer('ظل توني',[g.shape(ell(915,1012,150,22),0x50000000)],T+90000);ts=g.layers.pop()
o['layers']=g.layers[:back]+[ts,sh]+o['layers']+g.layers[back:]
# front greenery must stay above the raised arm
for l in g.layers[back:]: g.tracks.append({'channel':'z','target':{'id':l['id'],'type':'layer'},'keys':[{'frame':0.,'value':9000.,'interp':{'kind':'step'}}]})
o['bones']+=g.bones;o['tracks']+=g.tracks
for c in o['ik_chains']:
  if c['id'] in(T+52,T+54): c['bend']=BEND
o['camera']=dict(x=0.,y=0.,zoom=1.,rot=0.)
def cam(ch,k): o['tracks'].append({'channel':ch,'target':{'type':'camera'},'keys':[{'frame':float(f),'value':float(v),'interp':{'kind':'ease'}} for f,v in k]})
cam('sx',[(0,1),(70,1),(124,1.42),(174,1.42),(206,1.46),(256,1.46),(290,1.3),(F-1,1.24)])
cam('x',[(0,0),(70,0),(124,-15),(F-1,-15)]);cam('y',[(0,0),(70,0),(124,52),(174,52),(206,62),(256,62),(290,40),(F-1,30)])
save(o,'park_meeting.risha')
