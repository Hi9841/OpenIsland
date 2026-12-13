"""Regenerate the OpenIsland desktop art with numpy and Pillow."""
from pathlib import Path
import numpy as np
from PIL import Image, ImageDraw

folder=Path(__file__).parent
w,h=3840,2160
rng=np.random.default_rng(708)
X=np.arange(w,dtype=np.float32)
Y=np.arange(h,dtype=np.float32)[:,None]
def noise(period):
    knots=np.arange(0,w+period,period)
    return np.interp(X,knots,rng.normal(0,1,len(knots))).astype('f')
def grain():
    return rng.standard_normal((h,w), dtype='f')
d=np.hypot(X-.55*w,Y-.455*h)
r=.138*h
grey=9+38*(Y/h)**1.65+2.7*grain()+6*np.exp(-d/495)
rgb=np.repeat(grey[:,:,None],3,axis=2)
rgb[:,:,0]+=20*np.exp(-np.abs(d-r)/120)
for x,y in rng.integers([0,0],[w,int(.56*h)],(1100,2)):
    if .38*w<x<.62*w and y<.16*h:continue
    rgb[y:y+2,x:x+2]+=rng.uniform(22,112)
for i,v in enumerate([255-(Y-700)*.057,59-(Y-700)*.085,82-(Y-700)*.08]):
    a=np.clip(r-d+0.5,0,1)
    rgb[:,:,i]=rgb[:,:,i]*(1-a)+(v+grain()*5)*a
screen=8*np.sin((X+Y)*1.55)+8*np.cos((X-Y)*1.55)
for i,points in enumerate([
    [37,40,48,49,43,55,53,47,38,46,48],
    [54,44,39,51,55,59,56,55,49,43,38],
    [47,51,58,52,61,62,61,48,48,54,59],
    [53,59,57,64,69,67,63,66,59,51,49],
    [61,64,63,67,73,77,70,67,73,68,64],
    [68,69,74,72,75,80,85,78,73,75,72]]):
    ridge=np.interp(X,np.linspace(0,w,len(points)),points)*h/100
    relief=np.zeros(w)
    for p in [250,140,82,43,22,11,6,3]:
        relief+=noise(p)*p**.70*.66
    ridge=(ridge+relief).astype('f')
    depth=Y-ridge
    slope=sum(np.gradient(np.interp(X,np.arange(0,w,p),ridge[::p]))*p**.18 for p in [5,19,55,110])/4
    slope=np.clip(.48+slope*np.sign(.55*w-X)*.3,.12,1.).astype('f')
    warp=(X+(Y-1050)*(.18*np.sin(X/302)+.19*np.sin(Y/217))+14*np.sin(Y/38+X/145)).astype(int)%w
    light=(slope[warp]*.74+slope*.26)*np.exp(-np.maximum(depth,0)/115)
    texture=grain()*18+screen*1.6
    ink=10+np.clip((204-i*27)*light+texture-21,0,229)
    ink+= (5-i)*6*np.exp(-np.maximum(depth,0)/209)
    ink=ink*(.45+.55*np.sin(np.pi*X/w)**.65)
    ink=ink*np.clip((h-Y)/370,0,1)+8*np.clip((Y+370-h)/370,0,1)
    for c in range(3):
        np.copyto(rgb[:,:,c],ink,where=depth>=0)
art=Image.fromarray(np.uint8(np.clip(rgb,0,255)))
for width in [3840,1920,960]:
    art.resize((width,width*9//16),Image.Resampling.LANCZOS).save(folder/f'OpenIsland-{width}.png',compress_level=4)
