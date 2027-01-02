#!/usr/bin/env python3
"""Draw original industrial interface icons using only the Python standard library."""
import math
import pathlib
import struct
import zlib

ROOT = pathlib.Path(__file__).resolve().parents[1] / "assets" / "ui" / "icons"
INK = "#172b32"
EDGE = "#8eb5ad"
LIGHT = "#c5d9c7"
BLUE = "#39718a"
GOLD = "#e2b875"

def polygon(points, color):
    return ("polygon", points, color)

def line(a, b, color=EDGE, width=2):
    return ("line", (a, b, width), color)

def box(x, y, w, h, color):
    return polygon([(x,y),(x+w,y),(x+w,y+h),(x,y+h)],color)

def ellipse(x, y, rx, ry, color):
    return ("ellipse", (x,y,rx,ry), color)

def inside(shape, x, y):
    kind, data, _ = shape
    if kind == "ellipse":
        a,b,rx,ry = data
        return ((x-a)/rx)**2 + ((y-b)/ry)**2 <= 1
    if kind == "line":
        (a,b),(c,d),w = data
        t = max(0,min(1,((x-a)*(c-a)+(y-b)*(d-b))/max((c-a)**2+(d-b)**2,1e-9)))
        return (x-a-t*(c-a))**2+(y-b-t*(d-b))**2 <= (w/2)**2
    result = False
    for (a,b),(c,d) in zip(data,data[1:]+data[:1]):
        if (b>y)!=(d>y) and x < (c-a)*(y-b)/(d-b)+a:
            result = not result
    return result

def svg_shape(shape):
    kind,data,color=shape
    if kind=="polygon":
        return '<polygon points="'+' '.join(f'{x},{y}' for x,y in data)+f'" fill="{color}"/>'
    if kind=="ellipse":
        x,y,rx,ry=data
        return f'<ellipse cx="{x}" cy="{y}" rx="{rx}" ry="{ry}" fill="{color}"/>'
    (x,y),(a,b),w=data
    return f'<line x1="{x}" y1="{y}" x2="{a}" y2="{b}" stroke="{color}" stroke-width="{w}" stroke-linecap="round"/>'

def common():
    return [box(0,0,128,128,INK), box(8,8,112,112,"#21363a"),
            line((12,28),(12,12),EDGE,3),line((12,12),(28,12),EDGE,3),
            line((100,116),(116,116),EDGE,3),line((116,116),(116,100),EDGE,3),
            polygon([(18,92),(63,70),(111,90),(65,113)],"#34464a")]

def solar():
    a=common()
    for x,y in [(20,58),(48,45),(46,77),(74,64)]:
        a += [line((x+15,y+15),(x+15,y+26),EDGE,4),
              polygon([(x,y),(x+25,y-12),(x+43,y-3),(x+18,y+10)],EDGE),
              polygon([(x+3,y),(x+25,y-10),(x+39,y-3),(x+18,y+7)],BLUE)]
        for t in (0.33,0.66):
            a.append(line((x+3+22*t,y-10*t),(x+18+21*t,y+7-10*t),LIGHT,1))
    return a

def nuclear():
    a=common()+[polygon([(21,76),(64,55),(105,74),(64,94)],EDGE),
                polygon([(21,76),(64,94),(64,104),(21,86)],"#576b6d"),
                polygon([(64,94),(105,74),(105,84),(64,104)],"#405659")]
    for x,y in [(43,67),(77,51)]:
        a += [polygon([(x-12,y),(x-8,y-23),(x-10,y-35),(x+10,y-35),(x+8,y-23),(x+12,y)],LIGHT),
              ellipse(x,y,12,5,EDGE),ellipse(x,y-35,10,4,EDGE),ellipse(x,y-35,7,2.5,INK)]
    return a

def ore():
    a=common()+[polygon([(20,66),(55,48),(83,61),(48,79)],LIGHT),
                polygon([(20,66),(48,79),(48,98),(20,84)],"#627776"),
                polygon([(48,79),(83,61),(83,80),(48,98)],"#455b5c")]
    for x,y in [(74,79),(91,70),(104,63)]:
        a += [box(x-7,y-23,14,24,EDGE),ellipse(x,y+1,7,3,EDGE),
              ellipse(x,y-23,7,3,LIGHT),ellipse(x,y-23,4,1.5,"#617b7b")]
    a += [polygon([(22,58),(34,45),(48,49),(37,63)],GOLD)]
    return a

def write_icon(name, shapes):
    folder=ROOT/"svg"
    folder.mkdir(parents=True,exist_ok=True)
    svg='<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 128 128">' + ''.join(map(svg_shape,shapes)) + '</svg>'
    (folder/(name+".svg")).write_text(svg,encoding="utf-8")
    # Sample at 2x for smooth diagonals.
    colors={c:tuple(bytes.fromhex(c[1:])) for _,_,c in shapes}
    rows=[]
    for y in range(128):
        row=bytearray([0])
        for x in range(128):
            samples=[]
            for ox,oy in ((.25,.25),(.75,.25),(.25,.75),(.75,.75)):
                color=next((colors[s[2]] for s in reversed(shapes) if inside(s,x+ox,y+oy)),(0,0,0))
                samples.append(color)
            row.extend(round(sum(v[i] for v in samples)/4) for i in range(3))
        rows.append(row)
    def chunk(t,d):
        return struct.pack(">I",len(d))+t+d+struct.pack(">I",zlib.crc32(t+d)&0xffffffff)
    png=b"\x89PNG\r\n\x1a\n"+chunk(b"IHDR",struct.pack(">IIBBBBB",128,128,8,2,0,0,0))
    png+=chunk(b"IDAT",zlib.compress(b"".join(rows),9))+chunk(b"IEND",b"")
    (ROOT/(name+".png")).write_bytes(png)

if __name__=="__main__":
    for name,draw in [("b_solar",solar),("b_nuclear",nuclear),("b_ore",ore)]:
        write_icon(name,draw())
