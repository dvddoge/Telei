"""Renderiza um mundo no Blender: terreno com alfa, posição de cada ponto e nuvens.
Uso: blender -b --factory-startup -P cena.py -- PASTA mundo largura amostras partes(cor,pos,nuvens)"""
import bpy, sys, os, numpy as np, math
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from mundos import *
pasta, nome, larg, spp, partes = sys.argv[sys.argv.index('--') + 1:]
larg, spp = int(larg), int(spp); m = MUNDOS[nome]; C = bpy.context; S = C.scene
bpy.ops.wm.read_factory_settings(use_empty=True); S = bpy.context.scene
S.render.engine = 'CYCLES'; pr = bpy.context.preferences.addons['cycles'].preferences
pr.compute_device_type = 'OPTIX'; pr.get_devices()
for d in pr.devices: d.use = d.type == 'OPTIX'
S.cycles.device = 'GPU'; S.cycles.samples = spp; S.cycles.use_denoising = True; S.cycles.denoiser = 'OPENIMAGEDENOISE'
S.cycles.use_adaptive_sampling = True; S.cycles.adaptive_threshold = .02
S.cycles.max_bounces = 6; S.cycles.volume_bounces = 3; S.cycles.sample_clamp_indirect = 6
S.render.resolution_x = larg; S.render.resolution_y = round(larg / ASPECTO); S.render.resolution_percentage = 100
S.render.film_transparent = True; S.view_settings.view_transform = 'Raw'
S.render.image_settings.file_format = 'OPEN_EXR'; S.render.image_settings.color_mode = 'RGBA'; S.render.image_settings.color_depth = '32'

def no(t, tipo, **k):
    a = t.nodes.new(tipo)
    for p, v in k.items():
        if p.startswith('i_'): a.inputs[p[2:].replace('_', ' ')].default_value = v
        else: setattr(a, p, v)
    return a
def material(nome):
    x = bpy.data.materials.new(nome); x.use_nodes = True; x.node_tree.nodes.clear()
    return x, x.node_tree, x.node_tree.links.new
def saida(t, l, sup=None, vol=None):
    o = no(t, 'ShaderNodeOutputMaterial')
    if sup: l(sup, o.inputs['Surface'])
    if vol: l(vol, o.inputs['Volume'])

# Câmera parada à beira da água.
cam = bpy.data.objects.new('cam', bpy.data.cameras.new('cam')); S.collection.objects.link(cam); S.camera = cam
cam.location = (0, 0, m['olho']); cam.rotation_euler = (math.pi / 2, 0, 0)
cam.data.angle = FOV; cam.data.clip_start = .001; cam.data.clip_end = 400
cam.data.shift_y = (m['horizonte'] - .5) / ASPECTO
# O mesmo céu que fica atrás ilumina a cena.
W, H = 2048, 1024
th = (np.arange(W) + .5) / W * 2 * np.pi - np.pi; ph = (np.arange(H) + .5) / H * np.pi - np.pi / 2
th, ph = np.meshgrid(th, ph)
# No Blender o centro da imagem aponta para +x com a direita em -y.
dirs = np.stack([np.cos(ph) * np.cos(-th), np.cos(ph) * np.sin(-th), np.sin(ph)], -1).astype(np.float32)
amb = np.ones((H, W, 4), np.float32); amb[..., :3] = gradiente(m, dirs)
img = bpy.data.images.new('ceu', W, H, float_buffer=True, is_data=True); img.pixels.foreach_set(amb.ravel())
w = bpy.data.worlds.new('w'); S.world = w; w.use_nodes = True; t = w.node_tree; t.nodes.clear()
ev = no(t, 'ShaderNodeTexEnvironment'); ev.image = img
bg = no(t, 'ShaderNodeBackground', i_Strength=m['ambiente']); t.links.new(ev.outputs[0], bg.inputs[0])
t.links.new(bg.outputs[0], no(t, 'ShaderNodeOutputWorld').inputs[0])
az, el, cor, forca = m['sol']
L = bpy.data.lights.new('sol', 'SUN'); L.energy = forca; L.angle = math.radians(1.6); L.color = lin(cor)
sol = bpy.data.objects.new('sol', L); S.collection.objects.link(sol)
sol.visible_glossy = nome != 'amanhecer'  # na entrada o reflexo do sol é do app
from mathutils import Vector
sol.rotation_euler = Vector(raio(az, el).tolist()).to_track_quat('Z', 'Y').to_euler()

terra = []
def malha(nome, v, faces, suaviza=True):
    me = bpy.data.meshes.new(nome); faces = np.asarray(faces, np.int32); k = faces.shape[1]
    me.vertices.add(len(v)); me.vertices.foreach_set('co', np.asarray(v, np.float32).ravel())
    me.loops.add(faces.size); me.loops.foreach_set('vertex_index', faces.ravel())
    me.polygons.add(len(faces)); me.polygons.foreach_set('loop_start', np.arange(0, faces.size, k, dtype=np.int32))
    me.update(calc_edges=True)
    if suaviza: me.polygons.foreach_set('use_smooth', np.ones(len(faces), bool))
    return me
def objeto(me, mat):
    o = bpy.data.objects.new(me.name, me); S.collection.objects.link(o)
    if mat: me.materials.append(mat)
    terra.append(o); return o

if 'cor' in partes or 'pos' in partes:
    a = np.load(f'{pasta}/{nome}-malha.npz'); col, li = int(a['col']), int(a['lin'])
    i = np.arange(col * li, dtype=np.int32).reshape(li, col)
    f = np.stack([i[:-1, :-1], i[:-1, 1:], i[1:, 1:], i[1:, :-1]], -1).reshape(-1, 4)
    me = malha('terreno', a['v'], f)
    rgba = np.ones((col * li, 4), np.float32); rgba[:, :3] = a['cor']
    at = me.attributes.new('cor', 'FLOAT_COLOR', 'POINT'); at.data.foreach_set('color', rgba.ravel())
    at = me.attributes.new('neve', 'FLOAT', 'POINT'); at.data.foreach_set('value', a['neve'])
    x, t, l = material('terreno')
    b = no(t, 'ShaderNodeBsdfPrincipled', i_Roughness=.92); b.inputs['Specular IOR Level'].default_value = .2
    l(no(t, 'ShaderNodeAttribute', attribute_name='cor').outputs['Color'], b.inputs['Base Color'])
    geo = no(t, 'ShaderNodeNewGeometry')
    n1 = no(t, 'ShaderNodeTexNoise', i_Scale=46., i_Detail=9., i_Roughness=.62); l(geo.outputs['Position'], n1.inputs['Vector'])
    bu = no(t, 'ShaderNodeBump', i_Strength=.55, i_Distance=.006); l(n1.outputs['Fac'] if 'Fac' in n1.outputs else n1.outputs[0], bu.inputs['Height']); l(bu.outputs[0], b.inputs['Normal'])
    saida(t, l, b.outputs[0]); objeto(me, x)
    # Lago: quase um espelho, com ondas que se alongam ao longe.
    x, t, l = material('agua')
    b = no(t, 'ShaderNodeBsdfPrincipled', i_Roughness=.05, i_IOR=1.33); b.inputs['Base Color'].default_value = (*lin(m['agua']), 1)
    geo = no(t, 'ShaderNodeNewGeometry'); mp = no(t, 'ShaderNodeMapping'); mp.inputs['Scale'].default_value = (1, 2.6, 1)
    l(geo.outputs['Position'], mp.inputs['Vector'])
    n1 = no(t, 'ShaderNodeTexNoise', i_Scale=30., i_Detail=5., i_Roughness=.5); l(mp.outputs[0], n1.inputs['Vector'])
    bu = no(t, 'ShaderNodeBump', i_Strength=.10, i_Distance=.004); l(n1.outputs[0], bu.inputs['Height']); l(bu.outputs[0], b.inputs['Normal'])
    saida(t, l, b.outputs[0])
    objeto(malha('agua', [(-30, -2, 0), (30, -2, 0), (30, 40, 0), (-30, 40, 0)], [(0, 1, 2, 3)]), x)

    pts = a['pts']
    if len(pts):
        rng = np.random.default_rng(2); modelos = []
        flor = nome == 'jardim'
        x, t, l = material('folha')
        b = no(t, 'ShaderNodeBsdfPrincipled', i_Roughness=.85); b.inputs['Specular IOR Level'].default_value = .15
        oi = no(t, 'ShaderNodeObjectInfo'); mx = no(t, 'ShaderNodeMix', data_type='RGBA'); l(oi.outputs['Random'], mx.inputs['Factor'])
        c0 = lin(m['pinho']); mx.inputs[6].default_value = (*(c0 * .7), 1); mx.inputs[7].default_value = (*(c0 * 1.35), 1)
        l(mx.outputs[2], b.inputs['Base Color'])
        if flor:
            tr = no(t, 'ShaderNodeBsdfTranslucent'); l(mx.outputs[2], tr.inputs[0]); ms = no(t, 'ShaderNodeMixShader', i_Fac=.35)
            l(b.outputs[0], ms.inputs[1]); l(tr.outputs[0], ms.inputs[2]); saida(t, l, ms.outputs[0])
        else: saida(t, l, b.outputs[0])
        for k in range(5):
            v, f = [], []
            if flor:  # copa de flores em cachos sobre um tronco curto
                cachos = [(rng.normal(0, .2, 2), rng.uniform(.45, .85), rng.uniform(.16, .27)) for _ in range(9)]
                for (cx, cy), cz, rr in cachos:
                    for _ in range(170):
                        q = rng.normal(size=3); q /= np.linalg.norm(q); p = np.array([cx, cy, cz]) + q * rr * rng.uniform(.75, 1.05) * [1, 1, .75]
                        u = np.cross(q, rng.normal(size=3)); u /= np.linalg.norm(u); w2 = np.cross(q, u); s = .032
                        j = len(v); v += [p + u * s, p + w2 * s, p - u * s, p - w2 * s]; f.append((j, j + 1, j + 2, j + 3))
                for q in range(6):
                    g0, g1 = q / 6 * 6.283, (q + 1) / 6 * 6.283; j = len(v)
                    v += [(math.cos(g0) * .03, math.sin(g0) * .03, 0), (math.cos(g1) * .03, math.sin(g1) * .03, 0), (math.cos(g1) * .015, math.sin(g1) * .015, .6), (math.cos(g0) * .015, math.sin(g0) * .015, .6)]; f.append((j, j + 1, j + 2, j + 3))
            else:  # pinheiro: saias de galhos caídos, cada ponta de um tamanho
                and_ = 11 + k; raio_ = rng.uniform(.15, .21)
                for s in range(and_):
                    q = s / and_; z0 = .10 + .86 * q; rr = raio_ * (1 - q) ** .85 + .012; lados = 13; al = .15 * (1 - q * .5); fase = rng.uniform(0, 6.28)
                    j = len(v); v.append((0, 0, z0 + al))
                    for g in range(lados * 2):
                        an = fase + g / (lados * 2) * 6.283; c = (rng.uniform(.8, 1.15) if g % 2 == 0 else rng.uniform(.45, .62)) * rr
                        v.append((math.cos(an) * c, math.sin(an) * c, z0 - (.035 if g % 2 == 0 else -.01) * (1 - q)))
                    for g in range(lados * 2): f.append((j, j + 1 + g, j + 1 + (g + 1) % (lados * 2)))
                f = [(*q, q[2]) if False else q for q in f]
            me = malha(f'planta{k}', v, f, False); me.materials.append(x); modelos.append(me)
        col_ = bpy.data.collections.new('plantas'); S.collection.children.link(col_)
        for k, me in enumerate(modelos):
            # Um ponto por árvore, repetindo o modelo: milhões de faces sem pesar.
            sel = pts[k::5]; pm = bpy.data.meshes.new(f'p{k}')
            pm.vertices.add(len(sel)); pm.vertices.foreach_set('co', sel[:, :3].ravel())
            for nm, j in (('tam', 3), ('giro', 4)):
                at = pm.attributes.new(nm, 'FLOAT', 'POINT'); at.data.foreach_set('value', sel[:, j].copy())
            base_ = bpy.data.objects.new(f'b{k}', me); col_.objects.link(base_); base_.location = (0, -50, 0); base_.hide_render = True
            o = bpy.data.objects.new(f'i{k}', pm); S.collection.objects.link(o); terra.append(o)
            g = bpy.data.node_groups.new(f'g{k}', 'GeometryNodeTree'); g.interface.new_socket('G', in_out='INPUT', socket_type='NodeSocketGeometry'); g.interface.new_socket('G', in_out='OUTPUT', socket_type='NodeSocketGeometry')
            gi, go = no(g, 'NodeGroupInput'), no(g, 'NodeGroupOutput'); ins = no(g, 'GeometryNodeInstanceOnPoints'); inf = no(g, 'GeometryNodeObjectInfo'); inf.inputs['Object'].default_value = base_
            A = [no(g, 'GeometryNodeInputNamedAttribute', data_type='FLOAT') for _ in range(2)]
            A[0].inputs['Name'].default_value = 'tam'; A[1].inputs['Name'].default_value = 'giro'
            cx = no(g, 'ShaderNodeCombineXYZ'); G = g.links.new
            G(A[1].outputs['Attribute'], cx.inputs['Z']); G(gi.outputs[0], ins.inputs['Points']); G(inf.outputs['Geometry'], ins.inputs['Instance'])
            G(cx.outputs[0], ins.inputs['Rotation']); G(A[0].outputs['Attribute'], ins.inputs['Scale']); G(ins.outputs[0], go.inputs[0])
            o.modifiers.new('g', 'NODES').node_group = g

def salva(arq):
    S.render.filepath = f'{pasta}/{nome}-{arq}.exr'; bpy.ops.render.render(write_still=True)
    im = bpy.data.images.load(S.render.filepath); im.colorspace_settings.name = 'Non-Color'
    p = np.empty(len(im.pixels), np.float32); im.pixels.foreach_get(p); W, H = im.size
    np.save(f'{pasta}/{nome}-{arq}.npy', p.reshape(H, W, 4)[::-1].astype(np.float32 if arq == 'pos' else np.float16)); os.remove(S.render.filepath)

if 'cor' in partes: salva('cor')
if 'pos' in partes:
    x, t, l = material('pos'); e = no(t, 'ShaderNodeEmission'); l(no(t, 'ShaderNodeNewGeometry').outputs['Position'], e.inputs[0]); saida(t, l, e.outputs[0])
    for o in list(bpy.data.meshes):
        if o.materials: o.materials[0] = x
    S.cycles.samples = 1; S.cycles.use_denoising = False; S.cycles.use_adaptive_sampling = False; S.cycles.pixel_filter_type = 'BOX'; S.cycles.filter_width = .01
    salva('pos')
if 'nuvens' in partes:
    for o in terra: o.hide_render = True
    n = m['nuvens']; zb, zt = n['base'], n['topo']
    bpy.ops.mesh.primitive_cube_add(size=1, location=(0, 26, (zb + zt) / 2)); o = bpy.context.object; o.scale = (70, 46, zt - zb)
    x, t, l = material('nuvem'); o.data.materials.append(x); mt = lambda op, a, b=None: conta(op, a, b)
    def conta(op, a, b=None, c=None):
        q = no(t, 'ShaderNodeMath', operation=op)
        for s, v in zip(q.inputs, (a, b, c)):
            if v is None: continue
            if isinstance(v, (int, float)): s.default_value = v
            else: l(v, s)
        return q.outputs[0]
    geo = no(t, 'ShaderNodeNewGeometry'); tc = no(t, 'ShaderNodeTexCoord'); P = geo.outputs['Position']
    mp = no(t, 'ShaderNodeMapping'); mp.inputs['Scale'].default_value = (1 / n['estica'], 1, 1.5); mp.inputs['Location'].default_value = (n['semente'] * 3.7, n['semente'] * 1.9, 0); l(P, mp.inputs['Vector'])
    g1 = no(t, 'ShaderNodeTexNoise', i_Scale=n['escala'], i_Detail=10., i_Roughness=.60, i_Distortion=.35); l(mp.outputs[0], g1.inputs['Vector'])
    sx = no(t, 'ShaderNodeSeparateXYZ'); l(P, sx.inputs[0])
    hh = conta('DIVIDE', conta('SUBTRACT', sx.outputs['Z'], zb), zt - zb)
    # Base reta e topo arredondado, como cúmulos.
    perfil = conta('ADD', conta('MULTIPLY', conta('POWER', hh, 2.), .20), conta('MULTIPLY', conta('SUBTRACT', 1., conta('MINIMUM', conta('MULTIPLY', hh, 8.), 1.)), .16))
    dens = conta('MULTIPLY', conta('MAXIMUM', conta('SUBTRACT', conta('SUBTRACT', g1.outputs[0], n['cobertura']), perfil), 0.), 150.)
    vs = no(t, 'ShaderNodeVolumePrincipled', i_Anisotropy=.35); vs.inputs['Color'].default_value = (.98, .97, .98, 1)
    l(conta('MINIMUM', dens, 11.), vs.inputs['Density']); saida(t, l, None, vs.outputs[0])
    S.cycles.volume_bounces = 5; S.render.resolution_x = min(larg, 1024); S.render.resolution_y = round(min(larg, 1024) / ASPECTO); S.cycles.samples = 192; S.cycles.use_adaptive_sampling = False
    salva('nuvens')
print('PRONTO', nome)
