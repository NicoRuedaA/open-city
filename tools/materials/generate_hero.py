#!/usr/bin/env python3
"""Materiales héroe de la Plaça d'Espanya: texturas PBR procedurales propias
(CC0, Proyecto Open City), reproducibles con solo la stdlib de Python 3.
Genera albedo + normal (desde altura) + roughness en assets/materials/hero/.
Sin fotos ni texturas de terceros: todo el dibujo es código de este archivo,
guiado por las referencias visuales de Nico (marès del Términus, piedra de
Sóller, celosías del Intermodal y la torre, crema/persianas verdes del
edificio curvo, pavimento oscuro con piezas claras, teja, césped, roca).
Uso: python3 tools/materials/generate_hero.py
"""
import hashlib, json, math, os, random, struct, sys, zlib

OUT = os.path.join(os.path.dirname(__file__), "..", "..", "assets", "materials", "hero")
S = 512  # tamaño base de los mapas repetibles

# ---------- utilidades ----------
def hash2(x, y, seed=0):
    h = (x * 374761393 + y * 668265263 + seed * 974634211) & 0xFFFFFFFF
    h = ((h ^ (h >> 13)) * 1274126177) & 0xFFFFFFFF
    return ((h ^ (h >> 16)) & 0xFFFF) / 65535.0

def noise(x, y, scale, seed=0):
    """Ruido de valor tileable en [0,1] con periodo `scale` celdas."""
    xi, yi = math.floor(x), math.floor(y)
    xf, yf = x - xi, y - yi
    u, v = xf * xf * (3 - 2 * xf), yf * yf * (3 - 2 * yf)
    def h(i, j): return hash2(i % scale, j % scale, seed)
    return (h(xi, yi) * (1-u) * (1-v) + h(xi+1, yi) * u * (1-v)
            + h(xi, yi+1) * (1-u) * v + h(xi+1, yi+1) * u * v)

def fbm(x, y, seed=0):
    return (0.55 * noise(x, y, 8, seed) + 0.30 * noise(x*2, y*2, 16, seed+1)
            + 0.15 * noise(x*4, y*4, 32, seed+2))

def clamp(v): return max(0, min(255, int(round(v))))
def mix(a, b, t): return tuple(a[i] + (b[i]-a[i]) * t for i in range(3))
def shade(c, f): return tuple(v * f for v in c)

def write_png(path, w, h, rows):
    raw = b"".join(b"\x00" + bytes(px for row in [r] for px in row) for r in rows)
    def chunk(tag, data):
        c = struct.pack(">I", len(data)) + tag + data
        return c + struct.pack(">I", zlib.crc32(tag + data) & 0xFFFFFFFF)
    png = (b"\x89PNG\r\n\x1a\n"
           + chunk(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 2, 0, 0, 0))
           + chunk(b"IDAT", zlib.compress(raw, 9))
           + chunk(b"IEND", b""))
    with open(path, "wb") as f: f.write(png)
    return hashlib.sha256(png).hexdigest()

def normal_from_height(height, strength=2.2):
    h, w = len(height), len(height[0])
    rows = []
    for y in range(h):
        row = []
        for x in range(w):
            dx = (height[y][(x+1) % w] - height[y][(x-1) % w]) * strength
            dy = (height[(y+1) % h][x] - height[(y-1) % h][x]) * strength
            inv = 1.0 / math.sqrt(dx*dx + dy*dy + 1.0)
            row += [clamp((-dx*inv*0.5+0.5)*255), clamp((dy*inv*0.5+0.5)*255),
                    clamp((inv*0.5+0.5)*255)]
        rows.append(row)
    return rows

def save_set(name, albedo, height, rough, manifest, strength=2.2):
    """albedo/rough: filas de píxeles RGB planos; height: matriz 0..1."""
    h, w = len(albedo), len(albedo[0]) // 3
    for suffix, rows in [("albedo", albedo),
                         ("normal", normal_from_height(height, strength)),
                         ("rough", rough)]:
        fn = f"{name}_{suffix}.png"
        manifest[fn] = write_png(os.path.join(OUT, fn), w, h, rows)
    print(" ", name, f"{w}x{h}")

def canvas(fn, size=S):
    """fn(u,v)->(rgb, height, rough01) con u,v en 0..1; devuelve mapas."""
    albedo, height, rough = [], [], []
    for y in range(size):
        arow, hrow, rrow = [], [], []
        for x in range(size):
            rgb, ht, rg = fn(x / size, y / size, x, y)
            arow += [clamp(rgb[0]), clamp(rgb[1]), clamp(rgb[2])]
            hrow.append(ht)
            g = clamp(rg * 255); rrow += [g, g, g]
        albedo.append(arow); height.append(hrow); rough.append(rrow)
    return albedo, height, rough

# ---------- materiales repetibles ----------
def ashlar(base, joint, rows_n, cols_n, seed, stain=0.10):
    """Sillería: hiladas con juntas retranqueadas y variación por bloque."""
    def fn(u, v, x, y):
        row = int(v * rows_n); off = 0.5 if row % 2 else 0.0
        col = int((u + off / cols_n) * cols_n)
        fu = ((u + off / cols_n) * cols_n) % 1.0; fv = (v * rows_n) % 1.0
        edge = min(fu, 1-fu) * (S/cols_n), min(fv, 1-fv) * (S/rows_n)
        j = min(edge)  # px a la junta
        tone = 0.90 + 0.20 * hash2(col, row, seed)
        n = fbm(u*8, v*8, seed) - 0.5
        grain = (hash2(x, y, seed+7) - 0.5) * 14
        streak = max(0.0, fbm(u*24, v*3, seed+3) - 0.62) * stain * 2.2
        c = shade(base, tone * (1 + n*0.16 - streak))
        c = tuple(c[i] + grain for i in range(3))
        if j < 2.2:
            t = j / 2.2
            c = mix(joint, c, t*t)
            return c, 0.25 + 0.55*t, 0.96
        bev = min(1.0, (j-2.2) / 5.0)
        return c, 0.72 + 0.28*bev + n*0.10, 0.92
    return fn

def plaster(base, seed, band_rows=0):
    def fn(u, v, x, y):
        n = fbm(u*8, v*8, seed) - 0.5
        grain = (hash2(x, y, seed+5) - 0.5) * 9
        streak = max(0.0, fbm(u*28, v*2.5, seed+2) - 0.66) * 0.35
        c = shade(base, 1 + n*0.13 - streak)
        c = tuple(c[i] + grain for i in range(3))
        ht = 0.6 + n*0.25
        if band_rows:
            fv = (v * band_rows) % 1.0
            if fv < 0.035:  # junta de planta
                c = shade(c, 0.78); ht = 0.3
        return c, ht, 0.94
    return fn

def louvers(base, dark, slats, vertical, seed):
    def fn(u, v, x, y):
        t = (u if vertical else v) * slats
        f = t % 1.0
        # perfil de lama: luz arriba, sombra en el hueco
        prof = math.sin(f * math.pi) ** 0.7
        n = (fbm(u*8, v*8, seed) - 0.5) * 0.10
        c = mix(dark, base, 0.25 + 0.75*prof)
        c = shade(c, 1 + n)
        if f > 0.90: c = shade(c, 0.45)  # rendija entre lamas
        return c, prof, 0.62
    return fn

def roof_tiles(seed):
    """Teja curva: canales verticales + solape horizontal."""
    def fn(u, v, x, y):
        cols, rows_n = 10, 6
        fu = (u * cols) % 1.0; fv = (v * rows_n) % 1.0
        col, row = int(u*cols), int(v*rows_n)
        barrel = math.sin(fu * math.pi)  # lomo de la teja
        tone = 0.86 + 0.28 * hash2(col, row, seed)
        # v8: teja apagada marrón-grisácea, no naranja uniforme
        base = mix((92, 66, 56), (110, 80, 66), hash2(row, col, seed+1))
        c = shade(base, tone * (0.55 + 0.55*barrel))
        if fv > 0.86: c = shade(c, 0.55 + 0.45*(fv-0.86)/0.14)  # sombra de solape
        n = (fbm(u*10, v*10, seed) - 0.5) * 0.14
        c = shade(c, 1+n)
        # manchas de humedad/musgo y alguna teja pálida repuesta
        damp = max(0.0, fbm(u*6, v*6, seed+5) - 0.60) * 1.1
        c = mix(c, (70, 66, 54), min(0.45, damp))
        if hash2(col*3, row*5, seed+6) > 0.93:
            c = mix(c, (148, 118, 96), 0.45)
        return c, barrel * (1 - fv*0.35), 0.95
    return fn

def paving(dark, light, cols, rows_n, light_cells, seed, joint=(38,38,40)):
    """Losas grandes oscuras con piezas claras salteadas (foto edificio curvo)."""
    def fn(u, v, x, y):
        col, row = int(u*cols), int(v*rows_n)
        fu, fv = (u*cols) % 1.0, (v*rows_n) % 1.0
        j = min(min(fu,1-fu)*(S/cols), min(fv,1-fv)*(S/rows_n))
        is_light = (col, row) in light_cells
        base = light if is_light else dark
        tone = 0.90 + 0.20 * hash2(col, row, seed)
        n = fbm(u*12, v*12, seed) - 0.5
        grain = (hash2(x, y, seed+9) - 0.5) * 16
        c = shade(base, tone * (1 + n*0.18))
        # desgaste y manchas (v8): suciedad en charcos secos, zonas
        # pulidas por el paso más claras y algún chicle/punto oscuro
        stain = max(0.0, fbm(u*6, v*6, seed+13) - 0.57) * 1.15
        c = mix(c, shade(base, 0.55), min(0.5, stain))
        worn = max(0.0, fbm(u*4+9, v*4, seed+17) - 0.62) * 1.3
        c = mix(c, shade(base, 1.35), min(0.35, worn))
        if hash2(x//3, y//3, seed+19) > 0.992:
            c = shade(c, 0.45)
        c = tuple(c[i] + grain for i in range(3))
        if j < 2.0:
            t = j / 2.0
            return mix(joint, c, t), 0.3 + 0.5*t, 0.97
        return c, 0.85 + n*0.1, 0.94
    return fn

def pale_hedge(seed):
    """Seto claro grisáceo (foto del monumento): salvia pálida de hoja
    fina y densa. No es grano de ruido (se leía como papel arrugado):
    ~15.000 hojitas ovaladas estampadas en capas de sombra a luz, con
    lomo central y huecos oscuros entre ellas; tileable por envoltura
    de coordenadas. El tile cubre 0,9 m en la malla de plaza.rs, así
    que cada hoja mide 1,2-2,3 cm. Determinista (random con semilla)."""
    rnd = random.Random(seed)
    alb = [[None]*S for _ in range(S)]
    hgt = [[0.0]*S for _ in range(S)]
    for y in range(S):
        for x in range(S):
            n = fbm(x/S*10, y/S*10, seed+2)
            alb[y][x] = mix((38, 50, 36), (62, 78, 54), n)
            hgt[y][x] = 0.12 + 0.18*n
    # capas de fondo a superficie: (nº hojas, oscuro, claro, altura)
    layers = [
        (5200, (54, 72, 48),   (84, 104, 68),    0.30),
        (5200, (78, 100, 66),  (116, 136, 94),   0.52),
        (3400, (108, 128, 92), (152, 166, 128),  0.74),
        (1100, (140, 156, 118), (182, 192, 158), 0.92),
    ]
    for count, dark, light, hbase in layers:
        for _ in range(count):
            cx, cy = rnd.random()*S, rnd.random()*S
            ang = rnd.random()*math.tau
            ln = 7.0 + rnd.random()*6.0
            wd = 3.0 + rnd.random()*2.2
            base = mix(dark, light, rnd.random())
            if rnd.random() < 0.05:  # hoja seca ocasional
                base = mix(base, (168, 156, 112), 0.55)
            ca, sa = math.cos(ang), math.sin(ang)
            r = int(ln*0.75) + 2
            for dy in range(-r, r+1):
                for dx in range(-r, r+1):
                    u = (dx*ca + dy*sa) / (ln*0.5)    # a lo largo
                    v = (-dx*sa + dy*ca) / (wd*0.5)   # a lo ancho
                    wlim = 1.0 - 0.45*max(0.0, u)**2  # punta estrecha
                    if u*u + (v/wlim)**2 > 1.0:
                        continue
                    x, y = int(cx+dx) % S, int(cy+dy) % S
                    dome = 1.0 - v*v
                    alb[y][x] = shade(base, 0.78 + 0.34*dome + 0.10*u)
                    hgt[y][x] = hbase + 0.22*dome
    def fn(u, v, x, y):
        return alb[y][x], hgt[y][x], 1.0
    return fn

def lawn(seed):
    def fn(u, v, x, y):
        n = fbm(u*14, v*14, seed)
        blade = hash2(x//2, y//3, seed+4)
        dry = max(0.0, fbm(u*5, v*5, seed+8) - 0.60) * 1.6
        # v8: verde oliva apagado mediterráneo, no verde campo de golf
        c = mix((58, 78, 38), (92, 110, 52), n)
        c = mix(c, (128, 118, 72), min(0.55, dry))
        c = shade(c, 0.82 + 0.36*blade)
        return c, 0.4 + 0.6*blade, 1.0
    return fn

def rock(seed):
    def fn(u, v, x, y):
        n = fbm(u*7, v*7, seed)
        ridge = 1.0 - abs(2*fbm(u*9, v*9, seed+6) - 1.0)
        crack = max(0.0, ridge - 0.93) * 4.0
        base = mix((104, 94, 80), (158, 146, 126), n)
        c = shade(base, 1 - min(0.38, crack))
        grain = (hash2(x, y, seed+3) - 0.5) * 18
        c = tuple(c[i] + grain for i in range(3))
        return c, n - crack*0.5, 0.98
    return fn

def water_ripple(seed):
    def fn(u, v, x, y):
        n = fbm(u*10, v*10, seed)
        # v8: agua oscura verdosa de fuente urbana, casi espejo
        c = mix((12, 42, 48), (24, 66, 66), n)
        return c, n, 0.42
    return fn

def glass_grid(seed):
    """Celosía de cristal oscuro de la torre: retícula de paños
    azul-negros con montantes y reflejo desigual por paño (fotos
    desde les Avingudes: torre oscura de cristal, no lamas grises)."""
    def fn(u, v, x, y):
        cols, rows_n = 10, 8
        cu, cv = u * cols, v * rows_n
        iu, iv = int(cu) % cols, int(cv) % rows_n
        fu, fv = cu - int(cu), cv - int(cv)
        frame = fu < 0.10 or fu > 0.90 or fv < 0.12 or fv > 0.88
        refl = hash2(iu, iv, seed)
        base = mix((7, 11, 17), (64, 86, 108), refl * 0.85)
        diag = max(0.0, 1.0 - abs((fu + fv) - 0.9) * 3.0) * 0.30
        c = shade(base, 1.0 + diag)
        if frame:
            c = (10, 12, 14)
        return c, 0.35 if frame else 0.62, 0.38
    return fn

# ---------- rótulos (fuente bitmap 5x7 propia) ----------
FONT = {  # 5x7, filas de arriba abajo
 'A':[".###.","#...#","#...#","#####","#...#","#...#","#...#"],
 'C':[".####","#....","#....","#....","#....","#....",".####"],
 'D':["####.","#...#","#...#","#...#","#...#","#...#","####."],
 'E':["#####","#....","#....","####.","#....","#....","#####"],
 'H':["#...#","#...#","#...#","#####","#...#","#...#","#...#"],
 'I':[".###.","..#..","..#..","..#..","..#..","..#..",".###."],
 'L':["#....","#....","#....","#....","#....","#....","#####"],
 'M':["#...#","##.##","#.#.#","#.#.#","#...#","#...#","#...#"],
 'N':["#...#","##..#","##..#","#.#.#","#..##","#..##","#...#"],
 'O':[".###.","#...#","#...#","#...#","#...#","#...#",".###."],
 'R':["####.","#...#","#...#","####.","#.#..","#..#.","#...#"],
 'S':[".####","#....","#....",".###.","....#","....#","####."],
 'T':["#####","..#..","..#..","..#..","..#..","..#..","..#.."],
 'U':["#...#","#...#","#...#","#...#","#...#","#...#",".###."],
 'B':["####.","#...#","#...#","####.","#...#","#...#","####."],
 'F':["#####","#....","#....","####.","#....","#....","#...."],
 'G':[".####","#....","#....","#.###","#...#","#...#",".###."],
 'J':["..###","...#.","...#.","...#.","...#.","#..#.",".##.."],
 'K':["#...#","#..#.","#.#..","##...","#.#..","#..#.","#...#"],
 'P':["####.","#...#","#...#","####.","#....","#....","#...."],
 'Q':[".###.","#...#","#...#","#...#","#.#.#","#..#.",".##.#"],
 'V':["#...#","#...#","#...#","#...#","#...#",".#.#.","..#.."],
 'W':["#...#","#...#","#...#","#.#.#","#.#.#","##.##","#...#"],
 'X':["#...#",".#.#.","..#..","..#..","..#..",".#.#.","#...#"],
 'Y':["#...#","#...#",".#.#.","..#..","..#..","..#..","..#.."],
 'Z':["#####","....#","...#.","..#..",".#...","#....","#####"],
 ' ':["....."]*7,
}
FONT['À'], FONT['Ó'], FONT['É'], FONT['È'] = FONT['A'], FONT['O'], FONT['E'], FONT['E']
FONT.update({
 '0':[".###.","#..##","#.#.#","##..#","#...#","#...#",".###."],
 '1':["..#..",".##..","..#..","..#..","..#..","..#..",".###."],
 '2':[".###.","#...#","....#","...#.","..#..",".#...","#####"],
 '3':["#####","...#.","..#..","...#.","....#","#...#",".###."],
 '9':[".###.","#...#","#...#",".####","....#","...#.",".##.."],
 '.':[".....",".....",".....",".....",".....",".##..",".##.."],
 "'":["..#..","..#..",".#...",".....",".....",".....","....."],
})
ACCENT = {'À': [(1,0)], 'Ó': [(3,0)], 'É': [(3,0)], 'È': [(1,0)]}  # píxeles extra

def sign(text, bg, fg, border=None, w=1024, h=192):
    """Rótulo legible: texto centrado, sin deformar (celda cuadrada)."""
    scale = min((w-64) // max(1, (len(text)*6-1)), (h-56) // 9)
    tw = (len(text)*6-1) * scale; th = 7 * scale
    x0, y0 = (w-tw)//2, (h-th)//2 + scale//2
    rows, height, rough = [], [], []
    for y in range(h):
        row, hrow, rrow = [], [], []
        for x in range(w):
            c, ht = bg, 0.55
            if border and (x < 10 or x >= w-10 or y < 10 or y >= h-10):
                c, ht = border, 0.8
            lx, ly = x - x0, y - y0
            if 0 <= lx < tw and 0 <= ly < th:
                ci, cx = divmod(lx // scale, 6); cy = ly // scale
                ch = text[ci] if ci < len(text) else ' '
                if cx < 5 and FONT.get(ch, FONT[" "])[cy][cx] == "#":
                    c, ht = fg, 0.9
            # acento sobre la vocal
            for i, ch in enumerate(text):
                for (ax, ay) in ACCENT.get(ch, []):
                    if x0 + (i*6+ax)*scale <= x < x0 + (i*6+ax+1)*scale and \
                       y0 - scale <= y < y0:
                        c, ht = fg, 0.9
            n = (hash2(x, y, 31) - 0.5) * 6
            row += [clamp(c[0]+n), clamp(c[1]+n), clamp(c[2]+n)]
            hrow.append(ht); rrow += [190, 190, 190]
        rows.append(row); height.append(hrow); rough.append(rrow)
    return rows, height, rough

def inscription(lines, w=640, h=480):
    """Inscripción del monumento: letras oscuras en relieve sobre roca
    clara porosa (primer plano de Nico), varias líneas centradas."""
    scale = min((w - 80) // max(len(t) * 6 - 1 for t in lines),
                (h - 80) // (len(lines) * 9 - 2))
    rows, height, rough = [], [], []
    for y in range(h):
        row, hrow, rrow = [], [], []
        for x in range(w):
            u, v = x / w, y / h
            n = fbm(u * 7, v * 7, 73)
            c = mix((150, 136, 112), (196, 182, 154), n)
            grain = (hash2(x, y, 76) - 0.5) * 22
            c = tuple(c[i] + grain for i in range(3))
            ht = 0.45 + 0.3 * n
            for li, text in enumerate(lines):
                tw = (len(text) * 6 - 1) * scale
                x0 = (w - tw) // 2
                y0 = (h - (len(lines) * 9 - 2) * scale) // 2 + li * 9 * scale
                lx, ly = x - x0, y - y0
                if 0 <= lx < tw and 0 <= ly < 7 * scale:
                    ci, cx = divmod(lx // scale, 6)
                    cy = ly // scale
                    ch = text[ci] if ci < len(text) else ' '
                    if cx < 5 and FONT.get(ch, FONT[' '])[cy][cx] == '#':
                        c, ht = (38, 34, 40), 0.95
            row += [clamp(c[0]), clamp(c[1]), clamp(c[2])]
            hrow.append(ht); rrow += [235, 235, 235]
        rows.append(row); height.append(hrow); rough.append(rrow)
    return rows, height, rough

def shield(w=384, h=512):
    """Escudo azulado de bronce del monumento: campo oscuro con
    franjas verticales y corona, sobre fondo de roca clara."""
    rows, height, rough = [], [], []
    for y in range(h):
        row, hrow, rrow = [], [], []
        for x in range(w):
            u, v = x / w, y / h
            n = fbm(u * 7, v * 7, 73)
            c = mix((150, 136, 112), (196, 182, 154), n)
            ht = 0.45 + 0.3 * n
            # silueta: rectángulo con punta inferior
            inside = 0.18 < u < 0.82 and 0.16 < v < 0.72
            tip = 0.72 <= v < 0.92 and abs(u - 0.5) < 0.32 * (0.92 - v) / 0.20
            border = inside and (u < 0.23 or u > 0.77 or v < 0.21)
            if inside or tip:
                stripe = int((u - 0.18) / 0.64 * 5) % 2 == 0
                c = (34, 44, 66) if stripe else (96, 78, 40)
                ht = 0.92
            if border:
                c, ht = (22, 28, 40), 0.98
            # corona sobre el escudo
            if 0.06 < v < 0.15 and 0.30 < u < 0.70:
                tooth = int((u - 0.30) / 0.40 * 5) % 2 == 0
                if v > 0.11 or tooth:
                    c, ht = (96, 78, 40), 0.95
            grain = (hash2(x, y, 77) - 0.5) * 14
            c = tuple(c[i] + grain for i in range(3))
            row += [clamp(c[0]), clamp(c[1]), clamp(c[2])]
            hrow.append(ht); rrow += [170, 170, 170]
        rows.append(row); height.append(hrow); rough.append(rrow)
    return rows, height, rough

def main():
    os.makedirs(OUT, exist_ok=True)
    manifest = {}
    sets = [
        # Términus: marès claro en sillares grandes
        ("mares", ashlar((216, 192, 152), (150, 132, 104), 6, 4, 11), 2.0),
        # Sóller: piedra más gris y menuda
        ("piedra_soller", ashlar((176, 162, 140), (116, 106, 92), 8, 6, 23), 2.2),
        # Curvo: revoco crema con junta de planta
        ("crema_curvo", plaster((232, 220, 196), 37, band_rows=2), 1.2),
        # Intermodal: celosía metálica clara horizontal
        ("celosia_intermodal", louvers((206, 208, 204), (96, 100, 102), 18, False, 41), 2.6),
        # Torre: celosía vertical oscura
        ("celosia_torre", glass_grid(43), 2.8),
        ("persiana_verde", louvers((52, 110, 84), (22, 54, 40), 16, False, 47), 2.4),
        ("persiana_negra", louvers((44, 46, 48), (14, 15, 16), 16, False, 53), 2.4),
        ("teja", roof_tiles(59), 2.6),
        # Pavimento oscuro de losas grandes con piezas claras salteadas
        ("pavimento_oscuro", paving((48, 50, 53), (56, 56, 54), 5, 5,
                                     {(1,0), (3,2), (4,4)}, 61), 1.6),
        ("seto_claro", pale_hedge(83), 1.1),
        # Acera de losas grises rectangulares (v8: gris más oscuro)
        ("acera_gris", paving((96, 97, 98), (118, 118, 114), 3, 6,
                               {(2,4)}, 67, joint=(62,63,64)), 1.4),
        ("cesped", lawn(71), 1.8),
        ("roca", rock(73), 3.2),
        ("agua", water_ripple(79), 1.0),
    ]
    only = set(sys.argv[1:])
    if not only or "nube" in only:
        # Nube cúmulo suave con alfa (sprite del cielo, foto de Nico):
        # elipse ruidosa con borde difuminado, blanco cálido arriba y
        # gris azulado en la base. RGBA, no repetible.
        w, h = 512, 256
        rows = []
        for y in range(h):
            row = []
            for x in range(w):
                u, v = x / w, y / h
                # varios lóbulos solapados + erosión ruidosa: sin borde
                # de elipse perfecta
                d = min(
                    ((u-0.38)/0.30)**2 + ((v-0.55)/0.30)**2,
                    ((u-0.58)/0.34)**2 + ((v-0.46)/0.34)**2,
                    ((u-0.74)/0.24)**2 + ((v-0.58)/0.26)**2,
                    ((u-0.50)/0.44)**2 + ((v-0.62)/0.24)**2,
                )
                n = fbm(u*7, v*7, 97) - 0.5
                n2 = fbm(u*18, v*18, 101) - 0.5
                a = max(0.0, min(1.0, (1.0 - d + n*1.15 + n2*0.45) * 2.1))
                a = a*a*(3-2*a)
                top = mix((232, 238, 248), (255, 253, 248), max(0.0, 1.0-v*1.4))
                row += [clamp(top[0]), clamp(top[1]), clamp(top[2]), clamp(a*255)]
            rows.append(row)
        raw = b"".join(b"\x00" + bytes(px for r in [row] for px in r) for row in rows)
        def chunk(tag, data):
            c = struct.pack(">I", len(data)) + tag + data
            return c + struct.pack(">I", zlib.crc32(tag + data) & 0xFFFFFFFF)
        png = (b"\x89PNG\r\n\x1a\n"
               + chunk(b"IHDR", struct.pack(">IIBBBBB", w, h, 8, 6, 0, 0, 0))
               + chunk(b"IDAT", zlib.compress(raw, 9))
               + chunk(b"IEND", b""))
        with open(os.path.join(OUT, "nube_albedo.png"), "wb") as f:
            f.write(png)
        manifest["nube_albedo.png"] = hashlib.sha256(png).hexdigest()
        print("  nube 512x256 RGBA")
    for name, fn, strength in sets:
        if only and name not in only: continue
        a, h, r = canvas(fn)
        save_set(name, a, h, r, manifest, strength)
    signs = [
        ("rotulo_terminus", sign("HOSTAL TÉRMINUS",
                                 (238, 230, 212), (52, 44, 36), (120, 96, 64))),
        ("rotulo_soller", sign("ESTACIÓ DE SÓLLER",
                               (44, 52, 58), (240, 238, 230), (150, 60, 44))),
        ("rotulo_intermodal", sign("INTERMODAL",
                                   (30, 62, 96), (245, 246, 248), None)),
        # Rótulo rojo de cubierta de la torre: banda roja sin marca inventada
        ("rotulo_torre", sign("PALMA", (168, 34, 36), (245, 245, 245), (240, 240, 240),
                              w=512, h=128)),
        # Locales genéricos de planta baja (v8), colores sobrios; los
        # coloca plaza.rs sobre los escaparates del generador.
        ("rotulo_cafe", sign("CAFÈ",
                             (52, 40, 32), (238, 226, 200), (150, 110, 64))),
        ("rotulo_xurreria", sign("XURRERIA",
                                 (122, 44, 32), (242, 232, 210), (238, 226, 200))),
        ("rotulo_forn", sign("FORN",
                             (74, 52, 34), (240, 230, 205), (196, 154, 92))),
        ("rotulo_llibreria", sign("LLIBRERIA",
                                  (38, 58, 52), (235, 232, 214), (170, 146, 96))),
        # Banda morada de parada «pl. d'Espanya» (foto de las
        # marquesinas), repetida en cada marquesina del kit.
        ("banda_morada", sign("PL. D'ESPANYA",
                              (62, 32, 110), (245, 243, 250), None,
                              w=1024, h=128)),
        ("inscripcion", inscription(["JAUME I", "31 DESEMBRE", "1229"])),
        ("escudo", shield()),
    ]
    for name, (a, h, r) in signs:
        if only and name not in only: continue
        save_set(name, a, h, r, manifest, 1.4)
    if only:  # regeneración parcial: conserva hashes del resto
        old = os.path.join(OUT, "manifiesto.json")
        if os.path.exists(old):
            prev = json.load(open(old)).get("files_sha256", {})
            prev.update(manifest); manifest = prev
    meta = {
        "license": "CC0-1.0",
        "authors": ["Proyecto Open City"],
        "provenance": "Texturas PBR procedurales propias generadas por "
                      "tools/materials/generate_hero.py (solo stdlib); sin "
                      "fotos ni assets de terceros; referencias visuales de "
                      "Nico solo como guía de color/ritmo.",
        "files_sha256": manifest,
    }
    with open(os.path.join(OUT, "manifiesto.json"), "w") as f:
        json.dump(meta, f, indent=2, ensure_ascii=False)
        f.write("\n")
    print("manifiesto.json:", len(manifest), "archivos")

if __name__ == "__main__":
    main()
