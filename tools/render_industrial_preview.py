import numpy as np, math, struct, zlib, pathlib
rng=np.random.default_rng(73)
def smooth(a,b,x):
 t=np.clip((x-a)/(b-a),0,1);return t*t*(3-2*t)
def noise(x,z):
 ix=np.floor(x);iz=np.floor(z);u=x-ix;v=z-iz;u=u*u*(3-2*u);v=v*v*(3-2*v)
 def h(a,b):
  q=np.sin(a*127.1+b*311.7)*43758.5453;return q-np.floor(q)
 return (h(ix,iz)*(1-u)+h(ix+1,iz)*u)*(1-v)+(h(ix,iz+1)*(1-u)+h(ix+1,iz+1)*u)*v
def river(z):return -19+7*np.sin(z*.055)+3*np.sin(z*.13)
def roadz(x):return 12-0.20*x+4*np.sin(x*.035)
def height(x,z):
 d=np.abs(x-river(z))
 hills=(10*np.exp(-((x+67)/19)**2-((z+30)/39)**2)+13*np.exp(-((x-61)/24)**2-((z+57)/22)**2)+8*np.exp(-((x+55)/22)**2-((z-67)/21)**2))
 rough=(noise(x*.055,z*.055)*.65+noise(x*.15+30,z*.15)*.35)
 h=1.0+1.9*noise(x*.025,z*.025)+hills*(.60+rough*.65)
 h*=.28+.72*smooth(7,15,d)
 blend=1-smooth(5.8,10.5,d)
 h=h*(1-blend)+(-.55+.04*noise(x*.3,z*.3))*blend
 # A continuous flat industrial pad and its access road
 pad=(1-smooth(23,31,np.abs(x-18)))*(1-smooth(17,24,np.abs(z+9)))
 h=h*(1-pad)+1.65*pad
 rd=1-smooth(2.2,4.5,np.abs(z-roadz(x)))
 h=h*(1-rd*(d>9))+1.5*rd*(d>9)
 # Terraced mineral excavation, kept clear of the river and road.
 r=np.sqrt(((x+47)/15)**2+((z+10)/11)**2)
 cut=(1-smooth(.72,1.05,r))
 h=h*(1-cut)+(-1.8+np.floor(np.clip(r,0,1)*5)*.65)*cut
 return h
P=[];C=[];N=[];M=[]
def tri(a,b,c,col,mat=0,ns=None):
 a=np.array(a,float);b=np.array(b,float);c=np.array(c,float)
 n=np.cross(b-a,c-a);n/=max(np.linalg.norm(n),1e-10)
 P.append([a,b,c]);C.append(col);N.append(ns if ns is not None else [n,n,n]);M.append(mat)
def box(x,y,z,sx,sy,sz,col,mat=2):
 v=np.array([[x+dx*sx/2,y+dy*sy/2,z+dz*sz/2] for dx,dy,dz in [(-1,0,-1),(1,0,-1),(1,0,1),(-1,0,1),(-1,1,-1),(1,1,-1),(1,1,1),(-1,1,1)]])
 for a,b,c,d in [(0,1,5,4),(1,2,6,5),(2,3,7,6),(3,0,4,7),(4,5,6,7),(3,2,1,0)]:
  tri(v[a],v[c],v[b],col,mat);tri(v[a],v[d],v[c],col,mat)
def cone(x,y,z,r1,r2,h,col,sides=7,mat=3,phase=0):
 for i in range(sides):
  a=phase+i*2*math.pi/sides;b=phase+(i+1)*2*math.pi/sides
  p=[x+r1*math.cos(a),y,z+r1*math.sin(a)];q=[x+r1*math.cos(b),y,z+r1*math.sin(b)]
  r=[x+r2*math.cos(b),y+h,z+r2*math.sin(b)];s=[x+r2*math.cos(a),y+h,z+r2*math.sin(a)]
  tri(p,r,q,col,mat);tri(p,s,r,col,mat)
# Terrain surface with smooth normals and per-face material
step=1.5
xs=np.arange(-160,161,step);zs=np.arange(-160,161,step)
X,Z=np.meshgrid(xs,zs);Y=height(X,Z)
dz,dx=np.gradient(Y,step,step)
norm=np.stack([-dx,np.ones_like(dx),-dz],axis=-1);norm/=np.linalg.norm(norm,axis=-1)[...,None]
for j in range(len(zs)-1):
 for i in range(len(xs)-1):
  x=xs[i]+step/2;z=zs[j]+step/2
  d=abs(x-river(z));rd=abs(z-roadz(x));pad=abs(x-18)<23 and abs(z+9)<17
  n=float(noise(x*.08,z*.08))
  if d<7 and not pad:col=[.085,.24,.27];mat=11
  elif rd<2.15:col=[.20,.205,.19];mat=14
  elif pad:col=[.31,.32,.29];mat=14
  elif Y[j,i]>5.0:col=[.29+.08*n,.28+.07*n,.23+.06*n];mat=15
  elif d<10:col=[.35,.31,.21];mat=10
  else:col=[.17+.11*n,.23+.12*n,.105+.065*n];mat=10
  pts=[(X[j,i],Y[j,i],Z[j,i]),(X[j+1,i],Y[j+1,i],Z[j+1,i]),(X[j+1,i+1],Y[j+1,i+1],Z[j+1,i+1]),(X[j,i+1],Y[j,i+1],Z[j,i+1])]
  ns=[norm[j,i],norm[j+1,i],norm[j+1,i+1],norm[j,i+1]]
  tri(pts[0],pts[1],pts[2],col,mat,[ns[0],ns[1],ns[2]])
  tri(pts[0],pts[2],pts[3],col,mat,[ns[0],ns[2],ns[3]])
# Bridge deck and road markings
bx=river(roadz(-19));bz=roadz(bx)
box(bx,1.35,bz,20,.42,5,[.34,.35,.32])
for zz in [bz-2.4,bz+2.4]:
 box(bx,1.8,zz,20,.14,.18,[.53,.52,.43])
for x in np.arange(-85,85,3.5):
 z=roadz(x)
 if abs(x-river(z))>11: y=float(height(x,z))+.045
 else:y=1.80
 box(x,y,z,1.45,.015,.11,[.70,.65,.43],4)
# Industrial campus, original buildings with roof seams, clerestories and services
def hall(x,z,w,d,h,tint):
 y=1.67
 box(x,y,z,w+1.0,.23,d+1.0,[.23,.24,.22])
 box(x,y+.23,z,w,h,d,tint)
 box(x,y+h+.23,z,w+.42,.23,d+.42,[.22,.26,.26])
 # pitched roof
 ridge=y+h+1.2; eave=y+h+.46
 tri((x-w/2,eave,z-d/2),(x,ridge,z-d/2),(x,ridge,z+d/2),[.26,.32,.33],2)
 tri((x-w/2,eave,z-d/2),(x,ridge,z+d/2),(x-w/2,eave,z+d/2),[.26,.32,.33],2)
 tri((x,ridge,z-d/2),(x+w/2,eave,z-d/2),(x+w/2,eave,z+d/2),[.30,.36,.36],2)
 tri((x,ridge,z-d/2),(x+w/2,eave,z+d/2),(x,ridge,z+d/2),[.30,.36,.36],2)
 for zz in np.arange(z-d/2+.3,z+d/2,.65):
  # roof standing seams
  tri((x-w/2,eave+.025,zz),(x,ridge+.025,zz),(x,ridge+.025,zz+.035),[.37,.40,.38],2)
  tri((x-w/2,eave+.025,zz),(x,ridge+.025,zz+.035),(x-w/2,eave+.025,zz+.035),[.37,.40,.38],2)
  tri((x,ridge+.025,zz),(x+w/2,eave+.025,zz),(x+w/2,eave+.025,zz+.035),[.39,.43,.41],2)
  tri((x,ridge+.025,zz),(x+w/2,eave+.025,zz+.035),(x,ridge+.025,zz+.035),[.39,.43,.41],2)
 # window bands and loading bays
 for xx in np.arange(x-w/2+.65,x+w/2-.3,1.15):
  box(xx,y+h*.63,z+d/2+.025,.82,h*.19,.045,[.105,.19,.21],6)
 for xx in np.arange(x-w/2+1.05,x+w/2-.5,2.2):
  box(xx,y+.25,z+d/2+.05,1.55,h*.46,.08,[.22,.26,.25])
  for yy in np.arange(y+.5,y+h*.44,.35):box(xx,yy,z+d/2+.10,1.45,.035,.035,[.31,.34,.31])
 for zz in np.arange(z-d/2+.5,z+d/2,.95):
  box(x+w/2+.02,y+h*.62,zz,.04,h*.19,.70,[.13,.22,.23],6)
 for zz in [z-d*.24,z+d*.24]:
  box(x,y+h+1.15,zz,1.0,.28,1.45,[.30,.32,.30])
  for off in [-.4,0,.4]:box(x,y+h+1.44,zz+off,.8,.03,.10,[.18,.20,.19])
# Command building, vehicle works, robotics works and computing centre.
hall(7,-15,9,12,3.6,[.39,.42,.36])
hall(20,-17,11,15,4.5,[.35,.39,.35])
hall(34,-16,8,12,3.7,[.39,.41,.36])
# Command tower and communications mast
box(5,1.9,-5,5,.25,4,[.23,.25,.22])
box(5,2.15,-5,4.4,3.5,3.4,[.40,.42,.37])
box(5,4.5,-3.27,4.1,.8,.06,[.11,.21,.23],6)
box(5,5.65,-5,4.8,.26,3.8,[.24,.29,.27])
cone(4,5.9,-5,.16,.09,2.7,[.34,.36,.33],8,2)
box(4,8.4,-5,1.2,.12,.2,[.45,.48,.43])
# Cooling towers and energy station
def cap(x,y,z,r,col):
 for i in range(18):
  a=2*math.pi*i/18;b=2*math.pi*(i+1)/18
  tri((x,y,z),(x+r*math.cos(b),y,z+r*math.sin(b)),(x+r*math.cos(a),y,z+r*math.sin(a)),col,2)
for x,z in [(33,-3),(38,-3)]:
 cone(x,1.7,z,1.65,1.1,2.2,[.43,.44,.39],18,2)
 cone(x,3.9,z,1.1,1.20,1.8,[.47,.48,.42],18,2)
 cone(x,5.7,z,1.24,1.24,.18,[.53,.53,.46],18,2)
 cap(x,5.87,z,1.05,[.15,.18,.17])
# Solar farm with cell grid
for x in [14,18,22,26]:
 for z in [-5,-2,1]:
  box(x,1.7,z,.16,.65,.16,[.34,.36,.33])
  box(x,2.32,z,3.25,.12,2.0,[.39,.43,.42])
  box(x,2.45,z,3.10,.05,1.86,[.09,.20,.27],6)
  for xx in np.arange(x-1.4,x+1.5,.39):
   box(xx,2.51,z,.018,.012,1.84,[.32,.43,.46])
  for zz in [z-.45,z,z+.45]:
   box(x,2.51,zz,3.08,.012,.018,[.32,.43,.46])
# Training and assembly apron with painted markings
box(5,1.66,3.6,12,.04,4.4,[.27,.29,.26])
for x in np.arange(0,11,1.5):
 box(x,1.71,5.4,.8,.015,.08,[.70,.63,.40])
# Concrete perimeter and mesh-filled sand barriers; open access at the south gate.
for x in np.arange(-4,41,1.8):
 for z in [-25.5,7.2]:
  if z>0 and 8<x<15:continue
  box(x,1.67,z,1.72,.9,.34,[.43,.43,.38])
  box(x,2.57,z,1.72,.08,.38,[.51,.50,.43])
for z in np.arange(-24,7,1.8):
 for x in [-4,40]:
  box(x,1.67,z,.34,.9,1.72,[.43,.43,.38])
  box(x,2.57,z,.38,.08,1.72,[.51,.50,.43])
for x in np.arange(16,29,1.1):
 box(x,1.67,6.1,1.0,.6,.65,[.48,.42,.29])
 for xx in [x-.46,x+.46]:box(xx,1.72,6.1,.035,.63,.7,[.32,.34,.29])
# Mineral processing plant and silos beside a terraced open pit.
y=float(height(-39,-20))
box(-39,y,-20,7,.22,5,[.29,.28,.23])
box(-39,y+.22,-20,5.8,2.8,3.8,[.38,.39,.32])
box(-39,y+3.02,-20,6.2,.24,4.1,[.25,.30,.29])
for x in [-43,-41,-37]:
 yy=float(height(x,-24))
 cone(x,yy,-24,.85,.85,3.1,[.43,.44,.38],12,2)
 cone(x,yy+3.1,-24,.85,.24,.65,[.36,.39,.35],12,2)
for _ in range(100):
 x=float(rng.uniform(-56,-37));z=float(rng.uniform(-16,-4))
 yy=float(height(x,z))
 cone(x,yy,z,float(rng.uniform(.12,.48)),.03,float(rng.uniform(.15,.55)),[.38,.32,.23],5,3)
# Tree stands: layered crowns and trunks
def canopy(x,y,z,rx,ry,rz,col):
 rings=4;sides=7
 pts=[];ns=[]
 for j in range(rings+1):
  a=-math.pi/2+j*math.pi/rings
  pp=[];nn=[]
  for i in range(sides):
   b=2*math.pi*i/sides
   wob=1+.12*math.sin(i*7.2+j*4.7+x)
   v=np.array([math.cos(a)*math.cos(b),math.sin(a),math.cos(a)*math.sin(b)])
   pp.append(np.array([x+rx*v[0]*wob,y+ry*v[1],z+rz*v[2]*wob]))
   nn.append(v)
  pts.append(pp);ns.append(nn)
 for j in range(rings):
  for i in range(sides):
   k=(i+1)%sides
   tri(pts[j][i],pts[j+1][i],pts[j+1][k],col,3,[ns[j][i],ns[j+1][i],ns[j+1][k]])
   tri(pts[j][i],pts[j+1][k],pts[j][k],col,3,[ns[j][i],ns[j+1][k],ns[j][k]])
for _ in range(2450):
 x=float(rng.uniform(-92,92));z=float(rng.uniform(-78,78))
 if abs(x-river(z))<10 or abs(z-roadz(x))<5 or (abs(x-18)<28 and abs(z+9)<22) or ((x+47)/19)**2+((z+10)/15)**2<1:continue
 density=float(noise(x*.045+13,z*.045))
 if density<.43 or rng.random()>density*.88:continue
 y=float(height(x,z));h=float(rng.uniform(1.6,3.8));r=h*float(rng.uniform(.23,.37))
 cone(x,y,z,.12,.08,h*.36,[.20,.15,.09],5,3)
 tint=float(rng.uniform(.75,1.18));col=[.105*tint,.19*tint,.09*tint]
 if rng.random()<.70:
  for ox,oz,oy in [(-.45,.12,.60),(.43,-.22,.65),(0,0,.79)]:
   canopy(x+ox*r,y+h*oy,z+oz*r,r*.75,h*.24,r*.75,[col[0]*1.22,col[1]*1.13,col[2]*.94])
 else:
  cone(x,y+h*.22,z,r,0,h*.68,col,7,3,float(rng.random()))
  cone(x,y+h*.48,z,r*.75,0,h*.55,[v*1.10 for v in col],7,3)
P=np.asarray(P,np.float32);C=np.asarray(C,np.float32);N=np.asarray(N,np.float32);M=np.asarray(M,np.int32)
print('triangles',len(P),flush=True)
def basis(back):
 back=np.array(back,float);back/=np.linalg.norm(back);right=np.cross([0,1,0],back);right/=np.linalg.norm(right);up=np.cross(back,right)
 return np.stack([right,up,back],axis=1)
light=basis([-.55,1,.48]);cam=basis([.68,.95,1.0])
def project(points,b,w,h,span,center):
 v=(points-np.array(center))@b
 return np.stack([(v[...,0]/span*w)+w/2, h/2-v[...,1]/span*w, v[...,2]],axis=-1)
def raster(q,w,h,gb=False):
 depth=np.full((h,w),-1e9,np.float32)
 if gb:
  ids=np.full((h,w),-1,np.int32);bary=np.zeros((h,w,2),np.float32)
 for k,t in enumerate(q):
  x0=max(0,int(np.floor(t[:,0].min())));x1=min(w-1,int(np.ceil(t[:,0].max())))
  y0=max(0,int(np.floor(t[:,1].min())));y1=min(h-1,int(np.ceil(t[:,1].max())))
  if x1<x0 or y1<y0:continue
  a,b,c=t;den=(b[1]-c[1])*(a[0]-c[0])+(c[0]-b[0])*(a[1]-c[1])
  if abs(den)<1e-5:continue
  xx,yy=np.meshgrid(np.arange(x0,x1+1,dtype=np.float32)+.5,np.arange(y0,y1+1,dtype=np.float32)+.5)
  u=((b[1]-c[1])*(xx-c[0])+(c[0]-b[0])*(yy-c[1]))/den
  v=((c[1]-a[1])*(xx-c[0])+(a[0]-c[0])*(yy-c[1]))/den
  zz=u*a[2]+v*b[2]+(1-u-v)*c[2]
  sub=depth[y0:y1+1,x0:x1+1];mask=(u>=0)&(v>=0)&(u+v<=1)&(zz>sub)
  if not mask.any():continue
  sub[mask]=zz[mask]
  if gb:
   ids[y0:y1+1,x0:x1+1][mask]=k
   bary[y0:y1+1,x0:x1+1,0][mask]=u[mask];bary[y0:y1+1,x0:x1+1,1][mask]=v[mask]
 return (depth,ids,bary) if gb else depth
print('shadow',flush=True)
S=1536;shadow=raster(project(P,light,S,S,260,[0,0,0]),S,S)
W,H=1440,860
print('camera',flush=True)
depth,ids,bc=raster(project(P,cam,W,H,130,[0,0,0]),W,H,True)
out=np.zeros((H,W,3),np.float32);out[:]=[.13,.18,.19]
yy,xx=np.where(ids>=0);ii=ids[yy,xx];u=bc[yy,xx,0,None];v=bc[yy,xx,1,None];weights=np.concatenate([u,v,1-u-v],axis=1)
pos=np.sum(P[ii]*weights[...,None],axis=1);nor=np.sum(N[ii]*weights[...,None],axis=1);nor/=np.maximum(np.linalg.norm(nor,axis=1)[:,None],1e-6)
mat=M[ii];base=C[ii].copy()
# Continuous material masks avoid grid-aligned terrain edges.
x=pos[:,0];z=pos[:,2]
land=mat>=10
d=np.abs(x-river(z));rd=np.abs(z-roadz(x))
n=noise(x*.065,z*.065);n2=noise(x*.22+9,z*.22)
grass=np.stack([.15+.12*n,.21+.14*n,.085+.065*n],axis=1)
rock=np.stack([.30+.07*n,.28+.06*n,.23+.05*n],axis=1)
shore=np.stack([.35+.04*n,.30+.04*n,.19+.04*n],axis=1)
watercol=np.stack([.075+.025*n,.20+.05*n,.23+.05*n],axis=1)
rockmix=smooth(4.5,7.0,pos[:,1]+(n2-.5)*1.8)[:,None]
landcol=grass*(1-rockmix)+rock*rockmix
shoremix=(1-smooth(8.4,11.2,d+(n2-.5)*1.3))[:,None]
landcol=landcol*(1-shoremix)+shore*shoremix
wm=(1-smooth(6.7,8.1,d+(n2-.5)*.8))[:,None]
landcol=landcol*(1-wm)+watercol*wm
pad=(1-smooth(22.2,23.0,np.abs(x-18)))*(1-smooth(16.3,17.0,np.abs(z+9)))
road=(1-smooth(2.05,2.32,rd))*(1-wm[:,0])
pav=np.maximum(pad,road)[:,None]
pave=np.stack([.22+.025*n,.225+.025*n,.20+.02*n],axis=1)
landcol=landcol*(1-pav)+pave*pav
pit=np.sqrt(((x+47)/15)**2+((z+10)/11)**2)
pm=(1-smooth(.93,1.08,pit))[:,None]
soil=np.stack([.38+.08*n,.30+.07*n,.20+.05*n],axis=1)
landcol=landcol*(1-pm)+soil*pm
base[land]=landcol[land]
mat=np.where(land & (d<7) & (pad<.5),1,mat)
# Fine and broad surface variation in world space
x=pos[:,0];z=pos[:,2]
grain=noise(x*2.7+pos[:,1]*.8,z*2.7)*.55+noise(x*.42,z*.42)*.45
base*= (.78+.38*grain[:,None])
lv=light[:,2];diff=np.maximum(0,nor@lv)
sp=(pos@light);sx=np.clip(((sp[:,0]/260*S)+S/2).astype(int),0,S-1);sy=np.clip((S/2-sp[:,1]/260*S).astype(int),0,S-1)
shade=np.zeros(len(x))
for ox,oy in [(-1,-1),(0,-1),(1,-1),(-1,0),(0,0),(1,0),(-1,1),(0,1),(1,1)]:
 shade+=(shadow[np.clip(sy+oy,0,S-1),np.clip(sx+ox,0,S-1)]>sp[:,2]+.18)/9
sun=diff*(1-.78*shade)
rgb=base*(np.array([.23,.28,.30])+sun[:,None]*np.array([1.00,.90,.73]))
# Water micro-glints and shallow ripples
water=mat==1
ripple=np.sin(x[water]*7+z[water]*2+noise(x[water]*.5,z[water]*.5)*4)
rgb[water]+=np.maximum(ripple,0)[:,None]*.045
# Atmospheric distance, subtle film curve
dist=(pos@cam)[:,2];fog=np.clip((12-dist)/420,0,.10)[:,None]
rgb=rgb*(1-fog)+np.array([.34,.43,.44])*fog
rgb=np.clip(rgb,0,1);rgb=np.power(rgb,1/2.2)
out[yy,xx]=rgb
# PNG encoder
arr=np.uint8(np.clip(out*255,0,255));raw=b''.join(b'\0'+row.tobytes() for row in arr)
def chunk(t,d):return struct.pack('>I',len(d))+t+d+struct.pack('>I',zlib.crc32(t+d)&0xffffffff)
png=b'\x89PNG\r\n\x1a\n'+chunk(b'IHDR',struct.pack('>IIBBBBB',W,H,8,2,0,0,0))+chunk(b'IDAT',zlib.compress(raw,6))+chunk(b'IEND',b'')
(pathlib.Path(__file__).resolve().parents[1] / 'docs' / 'visuals' / 'industrial-valley.png').write_bytes(png)
print('saved',len(png),flush=True)
