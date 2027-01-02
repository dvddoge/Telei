"""Malha do terreno na grade da câmera: cada ponto cobre mais ou menos um pixel, perto ou longe.
Uso: python malha.py PASTA mundo"""
import sys, numpy as np
from scipy.ndimage import map_coordinates, gaussian_filter
from mundos import MUNDOS, lin, suave
from relevo import Ruido, fbm, X0, X1, Y0, Y1, SEED

pasta, nome = sys.argv[1:3]; m = MUNDOS[nome]; r = Ruido(SEED[nome] + 100)
a = np.load(f'{pasta}/{nome}-relevo.npz'); H = a['h']; n = H.shape[0]
suavidade = dict(jardim=2.2, fantasmas=1.6, horizonte=.5).get(nome, .8)
H = gaussian_filter(H, suavidade)
def amostra(f, x, y, o=3):
    return map_coordinates(f, [(y - Y0) / (Y1 - Y0) * (n - 1), (x - X0) / (X1 - X0) * (n - 1)], order=o, mode='nearest').astype(np.float32)
COL, LIN = 1700, 1100
t = np.linspace(-.70, .70, COL); d = np.geomspace(.06, 23.5, LIN)
T, D = np.meshgrid(t, d); X = (T * D).astype(np.float32); Y = D.astype(np.float32)
ok = np.abs(X) < 12.6; X = np.clip(X, -12.6, 12.6)
Z = amostra(H, X, Y)
e = .03
gx = (amostra(H, X + e, Y, 1) - amostra(H, X - e, Y, 1)) / (2 * e); gy = (amostra(H, X, Y + e, 1) - amostra(H, X, Y - e, 1)) / (2 * e)
decl = np.sqrt(gx * gx + gy * gy)
# Detalhe menor que a grade do relevo, mais forte nas encostas de pedra.
wx, wy = X + .05 * fbm(r, X, Y, 3, 2), Y + .05 * fbm(r, X + 9, Y, 3, 2)
det = np.zeros_like(Z); f, amp = 5., .055
aspereza = dict(jardim=.35, fantasmas=.5, horizonte=.55).get(nome, 1.)
for k in range(6):
    some = np.clip(1.6 - D * f * .0016, 0, 1)  # o que seria menor que um pixel não entra
    det += amp * some * (.62 - np.abs(r(wx * f + 7 * k, wy * f - 3 * k)) * 1.5); f *= 2.05; amp *= .5
forca = (.10 + suave(.15, 1.0, decl)) * suave(.0, .12, Z)
Z = Z + det * forca * aspereza
dZx = np.gradient(Z, axis=1) / np.maximum(np.gradient(X, axis=1), 1e-5); dZy = np.gradient(Z, axis=0) / np.maximum(np.gradient(Y, axis=0), 1e-5)
fino = np.sqrt(dZx ** 2 + dZy ** 2)
# Cor da superfície.
ru = fbm(r, X, Y, 2.3, 5) * .5; rf = fbm(r, X, Y, 14, 3) * .5
ro = lin(m['rocha'][0]), lin(m['rocha'][1]); re = lin(m['relva'][0]), lin(m['relva'][1])
mix = lambda a, b, q: a + (b - a) * q[..., None]
pedra = mix(ro[1] + Z[..., None] * 0, ro[0], np.clip(.5 + ru * .8 + rf * .5, 0, 1))
if nome == 'horizonte':
    faixa = Z * 21 + .7 * ru
    tom = .5 + .5 * np.sin(faixa * 2.1) * np.cos(faixa * .83 + 1.)
    pedra = mix(pedra * .74, lin('e8a06c') + pedra * 0, np.clip(tom, 0, 1) * .62)
verde = mix(re[0] + Z[..., None] * 0, re[1], np.clip(.5 + ru, 0, 1))
cor = mix(verde, pedra, suave(.42, .95, fino + ru * .3))
alt = lin(m['neve'][0]); z0, z1 = m['neve'][1:]
neve = suave(z0, z1, Z + ru * .35) * (1 - suave(.85, 1.5, fino + rf * .25))
cor = mix(cor, alt + cor * 0, neve)
beira = suave(.035, .0, Z)
cor = mix(cor, cor * .45, beira)
# Plantas: em terra firme, fora da neve e dos paredões.
rng = np.random.default_rng(5); alvo = dict(fantasmas=60000, jardim=12000, orbita=16000, vertice=9000, eclipse=13000, horizonte=0, amanhecer=15000)[nome]
pts = np.zeros((0, 5), np.float32)
if alvo:
    q = 2_500_000
    px = rng.uniform(-9, 9, q).astype(np.float32); py = (rng.uniform(.18, 1, q) ** 1.35 * 12).astype(np.float32)
    ok = np.abs(px) < .70 * py + .1; px, py = px[ok], py[ok]
    pz = amostra(H, px, py); g = np.hypot(amostra(H, px + e, py, 1) - pz, amostra(H, px, py + e, 1) - pz) / e
    bosque = fbm(r, px, py, .9, 4) + .25 * fbm(r, px, py, 5, 2)
    lim = dict(jardim=.05, fantasmas=-.35).get(nome, .02)
    teto = dict(jardim=1.6, fantasmas=2.0).get(nome, max(.34, m['neve'][1] * .8))
    ch = suave(lim, lim + .35, bosque) * suave(1.0, .6, g) * suave(.012, .03, pz) * suave(teto, teto * .6, pz)
    s = rng.random(px.size) < ch; px, py, pz = px[s][:alvo], py[s][:alvo], pz[s][:alvo]
    tam = rng.uniform(.65, 1.25, px.size) * dict(jardim=.085, fantasmas=.062).get(nome, .036)
    pts = np.stack([px, py, pz - .002, tam, rng.uniform(0, 6.28, px.size)], 1).astype(np.float32)
np.savez(f'{pasta}/{nome}-malha.npz', v=np.stack([X, Y, Z], -1).reshape(-1, 3), cor=cor.reshape(-1, 3).astype(np.float32), neve=neve.reshape(-1).astype(np.float32), col=COL, lin=LIN, pts=pts)
print(nome, 'malha', X.size, 'plantas', len(pts))
