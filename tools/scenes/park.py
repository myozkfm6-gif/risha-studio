import math,random
class Bg:
  def __init__(s): s.n=1000;s.layers=[];s.bones=[];s.tracks=[]
  def id(s): s.n+=1;return s.n
  def layer(s,name,strokes,bone=None):
    s.layers.append(dict(id=s.id(),name=name,kind='draw',visible=True,locked=False,opacity=1.0,blend='normal',bone=bone,cells=[dict(frame=0,strokes=strokes)],image=None,group='الحديقة'))
  def bone(s,name,x,y):
    i=s.id();s.bones.append({"color":0,"id":i,"length":60.0,"limit":None,"name":name,"parent":None,"rot":0.0,"sx":1.0,"sy":1.0,"x":x,"y":y});return i
  def keys(s,b,ch,ks,interp='ease'): s.tracks.append({'channel':ch,'target':{'id':b,'type':'bone'},'keys':[{'frame':float(f),'value':float(v),'interp':{'kind':interp}} for f,v in ks]})
  def shape(s,pts,fill,line=None,w=0,grad=None,angle=90,radial=False):
    c=lambda h:h if h>0xffffff else 0xff000000|h
    st=dict(id=s.id(),color=c(line) if line is not None else c(fill),width=float(w),brush='ink',opacity=1.0,points=[dict(x=float(x),y=float(y),p=1.0) for x,y in pts],fill=c(fill),closed=True,skin=None)
    if grad is not None: st['gradient']=dict(radial=radial,color2=c(grad) if grad else 0,angle=float(angle))
    return st
  def line(s,pts,col,w):
    return dict(id=s.id(),color=0xff000000|col,width=float(w),brush='ink',opacity=1.0,points=[dict(x=float(x),y=float(y),p=1.0) for x,y in pts],fill=None,closed=False,skin=None)
def ell(cx,cy,rx,ry,n=48,a0=0,a1=360): return [(cx+rx*math.cos(math.radians(a0+(a1-a0)*i/n)),cy+ry*math.sin(math.radians(a0+(a1-a0)*i/n))) for i in range(n+(a1-a0!=360))]
def blob(cx,cy,r,ry=None,k=9,amp=.09,ph=0,n=110):
  ry=ry or r;o=[]
  for i in range(n):
    a=2*math.pi*i/n;q=1+amp*abs(math.sin(k*a/2+ph));o.append((cx+r*q*math.cos(a),cy+ry*q*math.sin(a)))
  return o
def wave(y,amps,x0=-40,x1=1960,bot=1120,step=20):
  p=[(x,y+sum(a*math.sin(x/w+f) for a,w,f in amps)) for x in range(x0,x1+1,step)];return p+[(x1,bot),(x0,bot)]
def rr(x,y,w,h,r):
  o=[]
  for cx,cy,a in((x+w-r,y+r,-90),(x+w-r,y+h-r,0),(x+r,y+h-r,90),(x+r,y+r,180)):
    o+=[(cx+r*math.cos(math.radians(a+15*i)),cy+r*math.sin(math.radians(a+15*i))) for i in range(7)]
  return o
def park(F):
  g=Bg();random.seed(4);S=g.shape
  g.layer('سماء',[S([(-20,-20),(1940,-20),(1940,760),(-20,760)],0x5EC3F2,grad=0xE6F8FF)])
  g.layer('شمس',[S(ell(1560,170,180,180),0x30FFF3B0),S(ell(1560,170,140,140),0x40FFF3B0),S(ell(1560,170,106,106),0x60FFEFA0),S(ell(1560,170,78,78),0xFFE46B,0xF6B93B,6)])
  for i,(x,y,sc,dx) in enumerate(((330,150,1.1,70),(930,105,.8,55),(1330,235,.7,85),(1800,300,.6,45))):
    b=g.bone(f'غيمة {i+1}',x,y);g.keys(b,'x',[(0,x),(F,x+dx)],'linear')
    c=[(-95,12,48),(-40,-18,62),(30,-32,72),(95,2,54)]
    g.layer(f'غيمة {i+1}',[S(rr(x-140*sc,y+8*sc,285*sc,50*sc,24*sc),0xD3ECF9)]+[S(ell(x+a*sc,y+q*sc+8,r*sc,r*sc),0xD3ECF9) for a,q,r in c]+[S(rr(x-138*sc,y-2*sc,280*sc,48*sc,23*sc),0xFFFFFF)]+[S(ell(x+a*sc,y+q*sc-4,r*sc*.96,r*sc*.96),0xFFFFFF) for a,q,r in c],b)
  g.layer('تلال بعيدة',[S(wave(560,[(45,210,0),(18,90,1)]),0x9BDCB2,grad=0x7CCB98)])
  g.layer('تلال',[S(wave(620,[(38,260,2.2),(12,80,0)]),0x79CC7C,grad=0x5DB767)])
  # أشجار بعيدة
  L=[]
  for x in range(-10,1960,92):
    r=random.randint(46,74);y=676-random.randint(0,18);L.append(S(blob(x,y,r,r*.95,9,.08,x),random.choice([0x4FAE62,0x5ABB68,0x46A35A]),0x3A8C4D,4))
  g.layer('أشجار بعيدة',L)
  g.layer('عشب',[S(wave(712,[(7,170,.5)]),0x93DB5F,grad=0x58B446)])
  # سياج أبيض
  L=[S(rr(-20,742,1960,13,5),0xFFFFFF,0xB9D3DA,3),S(rr(-20,786,1960,13,5),0xFFFFFF,0xB9D3DA,3)]
  for x in range(0,1940,58): L.append(S([(x,722),(x+13,704),(x+26,722),(x+26,822),(x,822)],0xFFFFFF,0xB9D3DA,3))
  g.layer('سياج',L)
  # ممر
  g.layer('ممر',[S([(-40,868)]+[(x,868+6*math.sin(x/130)) for x in range(0,1921,30)]+[(1960,868),(1960,1012)]+[(x,1012+7*math.sin(x/110+1)) for x in range(1920,-1,-30)]+[(-40,1012)],0xF8E3B0,0xD9B874,7,grad=0xEBCB8C)]
    +[S(ell(x,y,rx,rx*.33,24),0xE2C082) for x,y,rx in ((130,905,24),(420,985,30),(660,900,17),(905,992,26),(1210,898,22),(1480,984,31),(1760,915,25),(300,930,12),(1085,940,13),(1620,940,15))])
  def tree(x,y,s,name,cols):
    b=g.bone(name,x,y-250*s);g.keys(b,'rot',[(f,.014*math.sin(f/26+x)) for f in range(0,F+1,10)])
    g.layer(name+' جذع',[S([(x-34*s,y),(x-22*s,y-150*s),(x-30*s,y-330*s),(x+30*s,y-330*s),(x+22*s,y-150*s),(x+38*s,y),(x+62*s,y+12*s),(x-60*s,y+12*s)],0xA66A3C,0x6E4224,6,grad=0x8A5530,angle=0),g.line([(x-8*s,y-40*s),(x-4*s,y-130*s)],0x7A4B29,5),g.line([(x+10*s,y-90*s),(x+8*s,y-190*s)],0x7A4B29,5)])
    a,m,h,ln=cols
    st=[S(blob(x+dx*s,y+dy*s,r*s,r*.92*s,11,.09,dx),a,ln,7) for dx,dy,r in((-120,-330,105),(125,-335,108),(0,-300,115),(-70,-440,112),(80,-445,112),(5,-520,100))]
    st+=[S(blob(x+dx*s,y+dy*s,r*s,r*.9*s,11,.08,dx),m) for dx,dy,r in((-118,-342,84),(118,-348,86),(0,-330,104),(-66,-452,92),(74,-458,92),(5,-530,80))]
    st+=[S(blob(x+dx*s,y+dy*s,r*s,r*.75*s,8,.09,dx),h) for dx,dy,r in((-92,-478,36),(40,-552,38),(-140,-368,28),(112,-492,28),(20,-400,26))]
    g.layer(name,st,b)
  tree(215,858,1.0,'شجرة يسار',(0x3E9E4F,0x57BC5C,0x86D977,0x2C7A3C))
  tree(1745,852,1.06,'شجرة يمين',(0x3A9A58,0x52B868,0x83D88B,0x297444))
  # مصطبة
  x=560
  L=[S(rr(x-95,846,13,40,3),0x55606B,0x363E47,4),S(rr(x+82,846,13,40,3),0x55606B,0x363E47,4),S(rr(x-90,752,11,100,3),0x55606B,0x363E47,4),S(rr(x+79,752,11,100,3),0x55606B,0x363E47,4)]
  L+=[S(rr(x-115,y,230,h,7),c,0x8A4E22,4) for y,h,c in((760,20,0xD98A47),(788,20,0xE2954F),(834,17,0xEBA35C))]
  g.layer('مصطبة',L)
  # عمود إنارة
  x=1370
  g.layer('عمود إنارة',[S(rr(x-7,520,14,345,4),0x4B5A66,0x2F3A43,4),S(rr(x-22,850,44,18,6),0x4B5A66,0x2F3A43,4),S([(x-30,520),(x+30,520),(x+22,448),(x-22,448)],0xFFF4C2,0x2F3A43,5),S([(x-34,448),(x+34,448),(x,416)],0x4B5A66,0x2F3A43,4)])
  L=[]
  for x,y,r in((40,868,58),(395,866,40),(470,872,30),(1500,866,42),(1560,872,54),(1885,868,60),(980,866,34),(1035,870,26)):
    L.append(S(blob(x,y-r*.45,r,r*.68,10,.1,x),0x58BE58,0x34863F,5))
    for k in range(5): L.append(S(ell(x+random.uniform(-.65,.65)*r,y-r*.45+random.uniform(-.4,.35)*r,6,6,14),random.choice([0xFF7FA5,0xFFD84D,0xFFFFFF,0xFF9A4D])))
  g.layer('شجيرات',L)
  # فراشة
  for i,(x,y,c) in enumerate(((760,400,0xFF8FB1),(1180,455,0xFFD166))):
    b=g.bone(f'فراشة {i+1}',x,y)
    g.keys(b,'x',[(f,x+120*math.sin(f/47+i*2)+f*.35*(1-2*i)) for f in range(0,F+1,6)],'linear');g.keys(b,'y',[(f,y+34*math.sin(f/15+i)) for f in range(0,F+1,6)],'linear')
    g.keys(b,'sx',[(f,1 if (f//4)%2 else .35) for f in range(0,F+1,4)],'linear')
    g.layer(f'فراشة {i+1}',[S(ell(x-11,y-7,11,9,18),c,0x5A3A4A,2.5),S(ell(x+11,y-7,11,9,18),c,0x5A3A4A,2.5),S(ell(x-8,y+7,8,7,18),c,0x5A3A4A,2.5),S(ell(x+8,y+7,8,7,18),c,0x5A3A4A,2.5),S(ell(x,y,2.6,11,14),0x4A2F3C)],b)
  back=len(g.layers)
  L=[S(wave(1030,[(6,60,0),(4,23,1)],step=8),0x6CC64B,0x3F9438,5,grad=0x4AA63C)]
  g.layer('عشب أمامي',L);L=[]
  for x in range(25,1920,74):
    x+=random.randint(-18,18);y=random.randint(1036,1062);c=random.choice([0xFF6F91,0xFFC93C,0xFFFFFF,0xB184F0,0xFF8A5C])
    L.append(g.line([(x,y+26),(x+2,y)],0x2F8A35,4));L+=[S(ell(x+9*math.cos(a*1.2566),y+9*math.sin(a*1.2566),7,7,14),c) for a in range(5)]+[S(ell(x,y,5.5,5.5,12),0xF4A300 if c!=0xFFC93C else 0xC9681C)]
  g.layer('ورد أمامي',L)
  return g,back
