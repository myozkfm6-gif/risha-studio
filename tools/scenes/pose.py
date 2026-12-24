from merge import *
import sys
from PIL import Image,ImageDraw
T,G=100000,200000
def base(bg=None):
  o=dict(schema=1,name='لقاء بالحديقة',width=1920,height=1080,fps=30,frames=360,background=0xffbfe6ff,next_id=300000,layers=[],bones=[],tracks=[],assets=[],ik_chains=[],meta={},smart_bones=[],switches=[],fx=[])
  add(o,X+'set_moho_tony.risha','T',[], 'توني');add(o,X+'set_moho_traveling_girl.risha','G',['Layer 1'],'البنت المسافرة')
  o['fx']=[x for x in o['fx'] if not(x['type']=='ik_pin' and x['target'] in(G+70,G+71))]
  # نشيل حركة توني الأصلية ونخلي بس تعتيم الطبقات
  o['tracks']=[t for t in o['tracks'] if not(t['target']['type']=='bone' and T<=t['target']['id']<G)]
  return o
def rest(o): return {b['id']:b for b in o['bones']}
def K(o,B,b,ch,keys,interp='ease',rel=True):
  add_=B[b][ch] if rel else 0
  track(o,b,ch,[(f,v+add_) for f,v in keys],interp=interp)
def place(o,w,x,y,s,flip,ax,ay):
  # wrapper: world = place + S*(p-anchor)
  sx=-s if flip else s
  track(o,w,'sx',[(0,sx)]);track(o,w,'sy',[(0,s)]);track(o,w,'x',[(0,x-sx*ax)]);track(o,w,'y',[(0,y-s*ay)])
