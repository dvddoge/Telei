"""Relevo dos mundos do Telei: cordilheiras cavadas por rios simulados (rios.rs).
Uso: python relevo.py SAIDA [mundo...]   Unidades em quilômetros, câmera na origem olhando para +y."""
import sys, subprocess, numpy as np
from scipy.ndimage import gaussian_filter

X0, X1, Y0, Y1 = -13., 13., -1., 25.

def grade(n):
    y, x = np.mgrid[0:n, 0:n].astype(np.float32) / (n - 1)
    return X0 + x * (X1 - X0), Y0 + y * (Y1 - Y0)

class Ruido:
    def __init__(self, seed):
        self.g = np.random.default_rng(seed).uniform(0, 2 * np.pi, (256, 256)).astype(np.float32)
    def __call__(self, x, y):
        i, j = np.floor(x).astype(int), np.floor(y).astype(int)
        u, v = x - i, y - j
        def canto(a, b):
            g = self.g[(j + b) & 255, (i + a) & 255]
            return np.cos(g) * (u - a) + np.sin(g) * (v - b)
        s = lambda t: t * t * t * (t * (t * 6 - 15) + 10)
        su, sv = s(u), s(v)
        a = canto(0, 0) * (1 - su) + canto(1, 0) * su
        b = canto(0, 1) * (1 - su) + canto(1, 1) * su
        return (a * (1 - sv) + b * sv) * 1.5

def fbm(r, x, y, f, n=6, ganho=.5):
    v, a = 0, 1.
    for k in range(n):
        v = v + a * r(x * f + k * 17.3, y * f - k * 9.1); f *= 2.03; a *= ganho
    return v

def cristas(r, x, y, f, n=7, ganho=.52):
    """Cristas que só ganham detalhe onde já são altas."""
    v, a, peso = 0, 1., 1.
    for k in range(n):
        s = np.clip(1 - np.abs(r(x * f + k * 31.7, y * f + k * 11.9)) * 1.25, 0, 1) ** 2.2 * peso
        v = v + a * s; peso = np.clip(s * 1.7, 0, 1); f *= 2.07; a *= ganho
    return v / 1.9

def suave(a, b, x):
    t = np.clip((x - a) / (b - a), 0, 1); return t * t * (3 - 2 * t)

def base(nome, x, y, r):
    """Devolve altura inicial, soerguimento e água de cada mundo."""
    wx = x + 1.1 * fbm(r, x, y, .13, 3); wy = y + 1.1 * fbm(r, x + 40, y, .13, 3)
    eixo = .8 * np.sin(y * .33 + .5) + .05 * y
    lado = np.abs(x - eixo) + .35 * fbm(r, x, y, .45, 4)
    n = fbm(r, wx, wy, .16, 4)
    fundo = lambda a, b: suave(a, b, y)
    praia = lambda larg, fim: (lado < larg) & (y < fim + .8 * n)
    h = .02 + .02 * fbm(r, x, y, 2., 4)
    if nome == 'orbita':
        u = (.25 + .9 * suave(-.5, .6, n)) * np.clip(suave(1.0, 5.5, lado) * .9 + fundo(9, 16), .03, 1.2)
        return h, u * .034, praia(1.5, 9.5)
    if nome == 'vertice':
        d = np.hypot(x + 2.7, (y - 12.5) * .9)
        u = (.25 + .7 * suave(-.5, .6, n)) * np.clip(suave(1.1, 6, lado) * .62 + fundo(11, 19) * .6, .03, 1)
        return h, (u + 1.9 * np.exp(-(d / 1.55) ** 2)) * .032, praia(1.6, 8.5)
    if nome == 'eclipse':
        u = (.2 + 1. * suave(-.4, .6, n)) * np.clip(suave(1.2, 7.5, lado) * .7 + fundo(8, 15), .03, 1.2)
        return h, u * .036, praia(1.7, 8.)
    if nome == 'jardim':
        u = (.45 + .5 * suave(-.5, .5, n)) * np.clip(suave(.4, 4, lado) * .42 + fundo(12, 19) * 1., .03, 1.2)
        return h, u * .03, praia(.55, 6.)
    if nome == 'fantasmas':
        u = (.35 + .7 * suave(-.5, .5, n)) * np.clip(suave(.4, 4, lado) * .5 + fundo(11, 18) * .85, .03, 1.2)
        return h, u * .03, praia(.6, 7.)
    if nome == 'horizonte':
        p = suave(-.10, .06, fbm(r, wx, wy, .24, 4, .5) + suave(1.6, 6, lado) * .34 - .20)
        return h + p * (1.25 + .5 * fbm(r, x, y, .1, 2)), h * 0, praia(.5, 24.)
    if nome == 'amanhecer':
        u = (.35 + .7 * suave(-.5, .5, n)) * np.clip(suave(1., 7, lado) * .6 + fundo(9, 17) * .8, .03, 1.2)
        return h, u * .03, praia(1.7, 10.)

SEED = dict(orbita=11, jardim=23, vertice=5, horizonte=34, eclipse=47, fantasmas=58, amanhecer=71)
#            passos  k     difusao talude
RIOS = dict(orbita=(110, .055, .010, 1.25), vertice=(110, .050, .006, 1.5), eclipse=(110, .055, .012, 1.2),
            jardim=(90, .050, .12, .8), fantasmas=(90, .052, .08, .9), horizonte=(26, .05, .0, 9.), amanhecer=(100, .055, .05, 1.))

if __name__ == '__main__':
    saida = sys.argv[1]
    for nome in sys.argv[2:] or SEED:
        n = 1024; x, y = grade(n); r = Ruido(SEED[nome])
        h, u, agua = base(nome, x, y, r)
        bruto = f'{saida}/{nome}.raw'
        np.stack([np.where(agua, 0, h), u, agua]).astype('<f4').tofile(bruto)
        subprocess.run([f'{saida}/rios.exe', bruto, bruto + '.out', str(n), *map(str, RIOS[nome])], check=True)
        h, area = np.fromfile(bruto + '.out', '<f4').reshape(2, n, n)
        fundo = gaussian_filter((agua > 0).astype(np.float32), 3)
        h = h - .05 * suave(.35, .9, fundo)
        if nome == 'horizonte':  # camadas duras e moles alternadas nos paredões
            z = h * 6.2 + .25 * fbm(r, x, y, .6, 3); k = np.floor(z); f = z - k
            h = .45 * h + .55 * (k + suave(.45, .8, f) - .25 * fbm(r, x, y, .6, 3)) / 6.2
        np.savez(f'{saida}/{nome}-relevo.npz', h=h.astype(np.float32), area=area)
