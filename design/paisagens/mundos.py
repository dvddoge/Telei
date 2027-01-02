"""Direção de arte dos mundos: céu, luz, névoa e materiais. Cores em sRGB, distâncias em quilômetros."""
import numpy as np

def lin(c):
    c = np.asarray(c, np.float32) if not isinstance(c, str) else np.array([int(c[i:i + 2], 16) / 255 for i in (0, 2, 4)], np.float32)
    return np.where(c <= .04045, c / 12.92, ((c + .055) / 1.055) ** 2.4)

FOV = np.radians(60); ASPECTO = 2048 / 880
# céu: elevação em graus e cor. sol: azimute (direita positivo), elevação, cor, força.
MUNDOS = dict(
    orbita=dict(
        ceu=[(-4, 'c79bd6'), (0, 'd9a3cf'), (3, 'b784d0'), (8, '7d57b8'), (16, '4b3390'), (28, '251a55'), (50, '140f33')],
        sol=(68, 13, 'ffc9ae', 3.6), brilhos=[(-14, 2, 'ffb0a8', .32, 14), (20, 0, 'ffa9b5', .07, 24)], ambiente=1.0,
        rocha=('5d5168', '3b3146'), neve=('f1ecff', .62, .95), relva=('2d2b3e', '3a3550'), pinho='1f2433',
        nevoa=dict(longe=36, baixa=.13, alcance=7), agua='0c0a1c', horizonte=.60, olho=.085,
        nuvens=dict(base=2.0, topo=3.1, cobertura=.575, escala=.30, estica=2.6, semente=3)),
    vertice=dict(
        ceu=[(-4, '4b9a9c'), (0, '5cb0ab'), (3, '3a8890'), (8, '1f5a6c'), (16, '123a50'), (28, '0b2236'), (50, '07131f')],
        sol=(58, 24, 'd5f0ff', 2.5), brilhos=[(-10, 4, '7dffd0', .07, 22)], ambiente=1.1,
        rocha=('3f5260', '263540'), neve=('f2fbff', .10, .86), relva=('2c4650', '35525a'), pinho='16292f',
        nevoa=dict(longe=38, baixa=.12, alcance=7), agua='06141a', horizonte=.62, olho=.085,
        nuvens=dict(base=1.5, topo=2.1, cobertura=.60, escala=.34, estica=3.2, semente=8)),
    eclipse=dict(
        ceu=[(-4, 'e9b196'), (0, 'f0b795'), (2, 'b89bb0'), (6, '5f7fc4'), (13, '2f4f9c'), (26, '152a63'), (50, '0a1534')],
        sol=(-40, 17, 'bcd4ff', 2.6), brilhos=[(-12, 12.4, '8fb6ff', .32, 8), (38, 0, 'ffa98a', .12, 20)], ambiente=.95,
        rocha=('4a5878', '2b3550'), neve=('eaf2ff', .55, .95), relva=('26304a', '313c58'), pinho='182036',
        nevoa=dict(longe=36, baixa=.12, alcance=7), agua='070c1c', horizonte=.62, olho=.085,
        nuvens=dict(base=2.4, topo=3.3, cobertura=.57, escala=.26, estica=3.0, semente=14)),
    jardim=dict(
        ceu=[(-4, 'ffc4bb'), (0, 'ffcabd'), (4, 'ff9fa6'), (9, 'e0749c'), (17, '95508f'), (29, '573a7a'), (50, '2e2450')],
        sol=(-62, 13, 'ffc09a', 4.6), brilhos=[(-24, 1, 'ffd9a8', .40, 16)], ambiente=.95,
        rocha=('7d566c', '4c364e'), neve=('ffe9ea', 1.9, 2.6), relva=('47324f', '63435f'), pinho='ffb4da',
        nevoa=dict(longe=34, baixa=.20, alcance=5.5), agua='22142a', horizonte=.60, olho=.40,
        nuvens=dict(base=2.2, topo=3.4, cobertura=.585, escala=.28, estica=2.4, semente=21)),
    horizonte=dict(
        ceu=[(-4, 'ffb877'), (0, 'ffc07c'), (4, 'ff9a62'), (9, 'e06a55'), (17, '98424f'), (29, '522a44'), (50, '2a1830')],
        sol=(-52, 10, 'ffb478', 4.6), brilhos=[(8.2, 5, 'ffd690', .55, 9), (8.2, 3, 'ff9a5c', .28, 30)], ambiente=.9,
        rocha=('b8603f', '7a3a30'), neve=('e39a68', 9, 9.1), relva=('9a5238', 'b36c48'), pinho='3a2a24',
        nevoa=dict(longe=30, baixa=.12, alcance=6), agua='2a1214', horizonte=.62, olho=.16,
        nuvens=dict(base=2.3, topo=2.9, cobertura=.55, escala=.24, estica=4.2, semente=31)),
    fantasmas=dict(
        ceu=[(-4, 'd98fc4'), (0, 'dc90c6'), (4, 'bd6cb4'), (9, '8a4699'), (17, '552c74'), (29, '2d1a4a'), (50, '170f2b')],
        sol=(-30, 20, 'ffc4ea', 2.4), brilhos=[(-12.5, 10.6, 'ffc0e4', .36, 9), (-12.5, 8, 'd070c8', .20, 28)], ambiente=.95,
        rocha=('4a3558', '2f2340'), neve=('f5dcf5', 9, 9.1), relva=('30223f', '3c2a4c'), pinho='1c1530',
        nevoa=dict(longe=17, baixa=.17, alcance=2.6), agua='150b20', horizonte=.64, olho=.22,
        nuvens=dict(base=1.8, topo=2.5, cobertura=.55, escala=.30, estica=3.0, semente=44)),
    # A entrada: o sol é do app, aqui só a luz dele sobre o vale.
    amanhecer=dict(
        ceu=[(-4, 'ffbe8a'), (0, 'ffc28c'), (6, 'f2a083'), (13, 'e0827d'), (22, 'a86a80'), (34, '6e4f80'), (50, '4c3a66')],
        sol=(4, 11, 'ffc890', 5.), brilhos=[(.2, 8, 'ffd9a0', .8, 12)], ambiente=.8,
        rocha=('7d5a68', '52394c'), neve=('ffe3d6', 1.2, 1.9), relva=('5a3d52', '6e4a5c'), pinho='2c1d30',
        nevoa=dict(longe=44, baixa=.13, alcance=8), agua='24131f', horizonte=.6875, olho=.10,
        nuvens=dict(base=2.0, topo=3.0, cobertura=.53, escala=.30, estica=3.0, semente=52)),
)

def suave(a, b, x):
    t = np.clip((x - a) / (b - a), 0, 1); return t * t * (3 - 2 * t)

def raio(az, el):
    az, el = np.radians(az), np.radians(el)
    return np.array([np.sin(az) * np.cos(el), np.cos(az) * np.cos(el), np.sin(el)], np.float32)

def raios(m, w, h, quadro=(0, 0, 1, 1)):
    """Direções da câmera. O horizonte fica onde o mundo pede, sem inclinar as verticais."""
    u = (np.arange(w) + .5) / w; v = (np.arange(h) + .5) / h
    u, v = np.meshgrid(u, v); t = np.tan(FOV / 2)
    d = np.stack([(u - .5) * 2 * t, np.ones_like(u), (m['horizonte'] - v) * 2 * t / ASPECTO], -1)
    return (d / np.linalg.norm(d, axis=-1, keepdims=True)).astype(np.float32)

def gradiente(m, d, el=None):
    """O ar: cor pela altura, aquecida perto de cada fonte de luz."""
    el = np.degrees(np.arcsin(np.clip(d[..., 2], -1, 1))) if el is None else np.full(d.shape[:-1], el, np.float32)
    el = np.where(el > 0, el * 1.75, el)
    xs = [p[0] for p in m['ceu']]; cs = np.stack([lin(p[1]) for p in m['ceu']])
    # Interpola na raiz cúbica para não escurecer o meio do degradê.
    c = np.stack([np.interp(el, xs, np.cbrt(cs[:, k])) ** 3 for k in range(3)], -1)
    for az, e, cor, forca, larg in m['brilhos']:
        a = np.degrees(np.arccos(np.clip(d @ raio(az, e), -1, 1)))
        c = c + lin(cor) * (forca * np.exp(-(a / larg) ** 1.35))[..., None]
    return c.astype(np.float32)
