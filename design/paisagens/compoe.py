"""Une o terreno, as nuvens, os astros e a névoa de cada mundo e grava as placas que o app anima.
Uso: python compoe.py PASTA SAIDA mundo...
  <n>-frente.jpg  terreno já dentro do ar     <n>-recorte.png  recorte do terreno
  <n>-fundo.jpg   céu, astros e nuvens        <n>-vivo.png     luzes que se mexem (céu) e água (chão)"""
import sys, numpy as np
from PIL import Image
from scipy.ndimage import gaussian_filter, zoom
from mundos import *
from relevo import Ruido, fbm
ORDEM = ['orbita', 'jardim', 'vertice', 'horizonte', 'eclipse', 'fantasmas', 'amanhecer']
W, H = 2048, 880

def srgb(c): c = np.clip(c, 0, 1); return np.where(c <= .0031308, c * 12.92, 1.055 * c ** (1 / 2.4) - .055)
def tom(c, exp=1.):
    """Ombro suave nas luzes: o sol brilha sem estourar a cor."""
    c = c * exp; k = .62
    return np.where(c < k, c, k + (1 - k) * (1 - np.exp(-(c - k) / (1 - k))))
def amplia(a):
    a = a.astype(np.float32); f = (H / a.shape[0], W / a.shape[1]) + (1,) * (a.ndim - 2)
    return a if a.shape[:2] == (H, W) else zoom(a, f, order=1, grid_mode=True, mode='nearest')

def disco(d, az, el, raio_g):
    """Coordenadas no disco de um astro: x à direita, y para cima, em raios."""
    f = raio(az, el); dir_ = np.array([np.cos(np.radians(az)), -np.sin(np.radians(az)), 0], np.float32); cima = np.cross(dir_, f)
    k = np.maximum(d @ f, 1e-3); t = np.tan(np.radians(raio_g)); return (d @ dir_) / k / t, (d @ cima) / k / t
def luz_de(ang, prof):
    a = np.radians(ang); v = np.array([np.cos(a), np.sin(a), prof], np.float32); return v / np.linalg.norm(v)

PLANETA = (-13.5, 10.2, 3.3)
LUAS = dict(jardim=(-15, 11.5, 1.9), fantasmas=(-12.5, 10.6, 2.5), eclipse=(-12, 12.4, .95))
TRILHO = dict(orbita=(-13, .28, 'efc3e6'), jardim=(-15, .40, 'ffe6cc'), fantasmas=(-12.5, .55, 'ffd0ea'), eclipse=(-12, .60, 'dfeaff'), horizonte=(8.2, .7, 'ffc078'))
def planeta(c, d, r, pix):
    az, el, rg = PLANETA; x, y = disco(d, az, el, rg); q = np.hypot(x, y); aa = pix / rg
    i = np.radians(-17); u, v = x * np.cos(i) + y * np.sin(i), -x * np.sin(i) + y * np.cos(i)
    z = np.sqrt(np.clip(1 - q * q, 0, 1)); L = luz_de(28, .42)
    lat = v * .96 + z * .28
    turb = fbm(r, u * 1.4 + 5, lat * 7, 1.0, 5)
    banda = .5 + .5 * np.sin(lat * 13 + turb * .7 + 1.3 * np.sin(lat * 5))
    cor = lin('a98bd8') * (1 - banda[..., None]) + lin('efc3d6') * banda[..., None]
    cor = cor * (1 - .35 * suave(.3, 1, np.abs(lat))[..., None])
    ndl = x * L[0] + y * L[1] + z * L[2]
    dia = suave(-.12, .75, ndl)
    abre = .235; rr = np.hypot(u, v / abre)
    sombra = suave(1.28, 1.36, np.hypot(u + .25, (v - .10) / abre)) * (1 - suave(2.15, 2.3, np.hypot(u + .25, (v - .10) / abre)))
    cor = cor * (dia * (1 - .45 * sombra))[..., None] * 1.15
    borda = (1 - z) ** 2.5 * suave(-.3, .6, ndl)
    cor = cor + lin('ffc7e6') * (borda * .55)[..., None]
    a = np.clip((1 - q) / aa + .5, 0, 1)[..., None]
    cor = cor + c * (1.0 - .35 * dia[..., None])          # o ar fica na frente do astro
    halo = np.exp(-np.maximum(q - 1, 0) * 5) * (1 - a[..., 0]) * suave(-.9, .8, x * L[0] + y * L[1])
    c = c + lin('e9a9e6') * (halo * .16)[..., None]
    c = c * (1 - a) + cor * a
    # Anéis: sulcos finos, sombra do planeta e passagem por trás.
    s = (rr - 1.35) / (2.25 - 1.35); dentro = suave(0, .03, s) * (1 - suave(.97, 1, s))
    sulco = np.interp(np.clip(s, 0, 1) * 399, np.arange(400), np.clip(.62 + gaussian_filter(np.random.default_rng(4).normal(size=400), 9) * 2.6, .15, 1))
    vao = 1 - .9 * np.exp(-((s - .66) / .025) ** 2)
    fr = dentro * sulco * vao * (.9 - .35 * s)
    atras = (v > 0) & (q < 1); fr = np.where(atras, 0, fr)
    esc = 1 - .85 * ((v > 0) & (u < 0)) * np.exp(-((v + u * .52) / .5) ** 2) * suave(2.4, 1.0, rr)
    anel = (lin('ffd9d6') * 1.0)[None, None] * (esc * .95)[..., None]
    return c * (1 - fr[..., None] * .75) + anel * fr[..., None] * .72

def lua(c, d, r, pix, az, el, rg, ang, prof, cor, sombra=.05, cheia=False):
    x, y = disco(d, az, el, rg); q = np.hypot(x, y); z = np.sqrt(np.clip(1 - q * q, 0, 1)); L = luz_de(ang, prof)
    mares = suave(-.25, .55, fbm(r, x * 1.1 + 3, y * 1.1, 1., 5)); gran = fbm(r, x, y, 5., 4)
    alb = (.72 + .28 * (1 - mares)) * (1 + .07 * gran)
    ndl = x * L[0] + y * L[1] + z * L[2]
    dia = suave(-.03, .42, ndl + .03 * gran) * alb
    a = np.clip((1 - q) * rg / pix + .5, 0, 1)
    c = c + lin(cor) * (np.exp(-np.maximum(q - 1, 0) * 1.6) * (.10 if not cheia else .16))[..., None]
    return c * (1 - a[..., None] * dia[..., None] * .8) + lin(cor) * (a * (dia * 1.05 + sombra * (1 - q * .4)))[..., None]

def sol(c, d, pix, az, el, rg, cor):
    x, y = disco(d, az, el, rg); q = np.hypot(x, y); a = np.clip((1 - q) * rg / pix + .5, 0, 1)[..., None]
    c = c + lin(cor) * (np.exp(-np.maximum(q - 1, 0) * 1.2) * .45)[..., None]
    # Já conta com o ombro de tom(), que amarelaria o disco.
    s = np.array([1.65, .79, .40]) * (1 - .55 * np.clip(.5 - y * .6, 0, 1)[..., None] * np.array([0, .34, .6]))
    return c * (1 - a) + s * 1.15 * a

def estrelas(n, seed):
    rng = np.random.default_rng(seed); im = np.zeros((H, W), np.float32)
    x, y = rng.integers(2, W - 2, n), (rng.random(n) ** 1.3 * (H * .62)).astype(int) + 2
    b = np.clip(rng.pareto(2.2, n) * .22 + .10, 0, 1.)
    np.add.at(im, (y, x), b)
    g = gaussian_filter(im, .75) * 3.4
    f = b > .72; im2 = np.zeros_like(im); np.add.at(im2, (y[f], x[f]), b[f])
    return np.clip(g + gaussian_filter(im2, 2.6) * 7, 0, 1)

def aurora(d, r):
    """Fitas: uma barra inferior nítida que se dobra, raios subindo dela e noite em volta."""
    az = np.degrees(np.arctan2(d[..., 0], d[..., 1])); el = np.degrees(np.arcsin(d[..., 2])); v = np.zeros(az.shape, np.float32)
    for k, (e0, incl, amp, alt, forca) in enumerate([(8.6, .10, 1.7, 3.6, 1.), (12.4, -.05, 1.1, 2.8, .5)]):
        for dobra in range(2):  # a fita passa na frente dela mesma
            x = az + 7 * dobra + k * 11
            b = e0 + incl * az + amp * np.sin(x * .15 + 1.2 * np.sin(x * .07)) + .45 * np.sin(x * .42 + k) + dobra * 1.1
            h = el - b
            raios_ = .62 + .42 * fbm(r, x * .8 + k * 9, h * .03, 1., 4) + .16 * r(x * 3.1, h * .05)
            vive = suave(-.35, .45, fbm(r, x * .075 + k * 4 + 1.7, az * 0 + dobra * 3.1, 1., 2)) * suave(34, 22, np.abs(az + 2))
            pe = suave(-.35, .25, h) * (np.exp(-np.maximum(h, 0) / alt * 1.5) + .8 * np.exp(-np.maximum(h, 0) / .5))
            v += forca * (1 - .5 * dobra) * pe * np.clip(raios_, .05, 1.3) * vive
    return np.clip(1 - np.exp(-v * .95), 0, 1)

def monta(pasta, nome):
    m = MUNDOS[nome]; r = Ruido(77); d = raios(m, W, H); pix = np.degrees(FOV) / W * 1.1
    el = np.degrees(np.arcsin(d[..., 2])); ceu = gradiente(m, d); c = ceu.copy()
    # Uma névoa de estrelas muito discreta dá textura ao alto do céu.
    alto = suave(4, 13, el)
    faixa = np.exp(-((d[..., 2] * 2.4 - d[..., 0] * .55 - .62) / .22) ** 2) * np.clip(.5 + fbm(r, d[..., 0] * 7, d[..., 2] * 7, 1., 5) * .8, 0, 1)
    forte = dict(jardim=.05, horizonte=.04).get(nome, .16)
    c = c + lin(m['ceu'][3][1]) * (faixa * alto * forte)[..., None]
    if nome == 'orbita': c = planeta(c, d, r, pix)
    if nome == 'jardim': c = lua(c, d, r, pix, *LUAS[nome], -62, -.25, 'fff1dc', .035)
    if nome == 'fantasmas': c = lua(c, d, r, pix, *LUAS[nome], 20, 1.6, 'ffe0f0', .1, True)
    if nome == 'eclipse': c = lua(c, d, r, pix, *LUAS[nome], 20, 1.8, 'f2f6ff', .1, True)
    if nome == 'horizonte': c = sol(c, d, pix, 8.2, 5.6, 1.9, 'ffc078')
    n = amplia(np.load(f'{pasta}/{nome}-nuvens.npy')); na = np.clip(n[..., 3:4], 0, 1)
    na = gaussian_filter(na, (1.6, 1.6, 0)); n = gaussian_filter(n, (1.2, 1.2, 0))
    some = suave(.6, 5, el)[..., None] * dict(horizonte=.9, vertice=.55).get(nome, .85)
    c = c * (1 - na * some) + (n[..., :3] * .88 + ceu * na * .12) * some
    if nome == 'amanhecer':  # o céu e o sol são do app; a placa leva só as nuvens
        so = n[..., :3] / np.maximum(na, .02); peso = gaussian_filter(na, (9, 9, 0)) + 1e-3
        cheio = np.stack([gaussian_filter(n[..., k], 9) for k in range(3)], -1) / peso; c = cheio + (so - cheio) * suave(.05, .4, na)
    est = estrelas(dict(jardim=380, horizonte=170).get(nome, 1500), 6) * suave(4.5, 12, el) * (1 - np.clip(na[..., 0] * 1.5, 0, 1))
    if nome == 'orbita':
        x, y = disco(d, *PLANETA); est *= np.hypot(x, y) > 2.3
    if nome in ('fantasmas', 'eclipse', 'jardim'):
        az, e, rg = LUAS[nome]; x, y = disco(d, az, e, rg); est *= np.hypot(x, y) > 1.08
    vivo = est
    if nome == 'amanhecer': vivo = (na * some)[..., 0]
    if nome == 'vertice': c = c + est[..., None] * lin('dff6ff') * .8; vivo = aurora(d, r) * (1 - na[..., 0] * .8)
    # Terreno dentro do ar: longe ganha a cor do céu, o vale guarda névoa.
    t = amplia(np.load(f'{pasta}/{nome}-cor.npy')); a = np.clip(t[..., 3:4], 0, 1); cor = t[..., :3] / np.maximum(a, 1e-3)
    p = np.load(f'{pasta}/{nome}-pos.npy')[..., :3]; vale = np.linalg.norm(p, axis=-1, keepdims=True) > 0
    p = amplia(p); z = np.maximum(p[..., 2], 0); dist = np.hypot(p[..., 0], p[..., 1])
    nv = m['nevoa']; rol = .75 + .5 * fbm(r, p[..., 0] * .35, p[..., 1] * .5 + z * 2, 1., 4)
    longe = 1 - np.exp(-(dist / nv['longe']) ** 1.35)
    baixa = (1 - np.exp(-np.maximum(dist - .8, 0) / nv['alcance'] * np.clip(rol, .1, 2))) * np.exp(-z / nv['baixa'])
    agua = (p[..., 2] < .0035) & (a[..., 0] > .5)
    # Ao longe o ar tem a cor do céu; no vale, a do horizonte.
    for cama, tom_, e, k in ((longe, .80, 4.2, 1.), (baixa, .78, 1.0, .74)):
        q = (np.where(agua, cama * .5, cama) * k)[..., None]; cor = cor * (1 - q) + gradiente(m, d, e) * tom_ * q
    frente = cor
    # O astro risca a água: um trilho que se abre e se quebra nas ondas.
    if nome in TRILHO:
        az0, forca, corl = TRILHO[nome]; u = (np.arange(W) + .5) / W; v_ = (np.arange(H) + .5) / H
        u0 = .5 + np.tan(np.radians(az0)) / (2 * np.tan(FOV / 2)); fundo_ = np.maximum(v_ - m['horizonte'], 0)[:, None]
        larg = .010 + fundo_ * .16; lane = np.exp(-((u[None] - u0) / larg) ** 2)
        onda = fbm(r, (u[None] - u0) / (fundo_ + .03) * 2.2, 5.5 / (fundo_ + .035) + 0 * u[None], 1., 3)
        frente = frente + lin(corl) * (lane * suave(-.15, .55, onda) * suave(0, .03, fundo_) * agua * forca)[..., None]
    # O pé do quadro fecha no tom do app, para o texto branco assentar.
    v = (np.arange(H) / H)[:, None]; pe = suave(.74, 1.02, v) * .42
    frente = frente * (1 - pe[..., None])
    exp = dict(horizonte=.92, jardim=.90, fantasmas=.86, eclipse=.78, orbita=.86, vertice=.95).get(nome, .95)
    return tom(c, exp), tom(frente, exp * dict(orbita=1.3, eclipse=1.15).get(nome, 1.)), a[..., 0], np.clip(vivo, 0, 1), gaussian_filter(agua.astype(np.float32), .8)

AUR = lin('39e6b0'), lin('7a6cf0')
if __name__ == '__main__':
    pasta, saida = sys.argv[1:3]
    for nome in sys.argv[3:]:
        fundo, frente, a, vivo, agua = monta(pasta, nome); i = ORDEM.index(nome)
        rng = np.random.default_rng(1); gr = lambda q: (srgb(q) * 255 + rng.uniform(-.5, .5, q.shape[:2] + (1,)) + .5).clip(0, 255).astype(np.uint8)
        # Fora do recorte a cor se estende, para a borda não puxar preto.
        b = a[..., None]; ch = np.stack([gaussian_filter(frente[..., k] * a, 3) for k in range(3)], -1) / np.maximum(gaussian_filter(a, 3), 1e-3)[..., None]
        frente = np.where(b > .98, frente, ch)
        Image.fromarray(gr(frente)).save(f'{saida}/{i}-frente.jpg', quality=90, subsampling=0)
        Image.fromarray((a * 255 + .5).astype(np.uint8)).save(f'{saida}/{i}-recorte.png', optimize=True)
        peq = (1536, 660)
        Image.fromarray(gr(fundo)).resize(peq, Image.LANCZOS).save(f'{saida}/{i}-fundo.jpg', quality=92, subsampling=0)
        mv = np.where(a > .5, agua, vivo)
        Image.fromarray((mv * 255 + .5).astype(np.uint8)).resize(peq, Image.LANCZOS).save(f'{saida}/{i}-vivo.png', optimize=True)
        v = vivo[..., None]; luz = (AUR[0] * (1 - v * 0) * v * .9) if nome == 'vertice' else v * .9
        if nome == 'amanhecer': d = raios(MUNDOS[nome], W, H); fundo = gradiente(MUNDOS[nome], d) * (1 - v) + fundo * v; luz = 0
        Image.fromarray(gr(np.clip((fundo + luz) * (1 - b) + frente * b, 0, 1))).save(f'{pasta}/{nome}-previa.png')
        print(nome, 'pronto')
