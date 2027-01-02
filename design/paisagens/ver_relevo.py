import numpy as np, sys
from PIL import Image
O=sys.argv[1]; W=Image.new('L',(4*410,2*410))
for k,n in enumerate(['orbita','vertice','eclipse','jardim','fantasmas','horizonte','amanhecer']):
    h=np.load(f'{O}/{n}-relevo.npz')['h']; gy,gx=np.gradient(h,26/h.shape[0]); s=np.clip((.55-.5*gx+.45*gy)/np.sqrt(1+gx*gx+gy*gy),0,1); s=np.where(h<0,.15,s)
    W.paste(Image.fromarray((s[::-1]*255).astype('uint8')).resize((400,400)),((k%4)*410,(k//4)*410))
W.save(f'{O}/relevos.png')
