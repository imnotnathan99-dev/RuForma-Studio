"""Geometry-only Python. Queue checked native modeling operations in one undo transaction."""
import math
_steps = []
def _plain(x):
    if isinstance(x, (int, float, str, bool)) or x is None: return x
    if isinstance(x, dict): return {k:_plain(v) for k,v in x.items()}
    return [_plain(v) for v in x]
def step(op, **fields):
    if len(_steps) >= 1000: raise ValueError('Split this build into batches of up to 1000 operations')
    _steps.append(dict(op=op, **_plain(fields)))
    return fields.get('name',fields.get('object'))
def add(shape, name, size, at=(0,0,0), color='#b8c4d0', **kw):
    if isinstance(size,(float,int)): size=(size,)*3
    at=kw.pop('position',kw.pop('location',at))
    return step('add',shape=shape,name=name,size=size,position=at,color=color,**kw)
def box(name='Box',size=1,at=(0,0,0),color='#b8c4d0',**kw):
    return add('Cube',name,size,at,color,**kw)
cube=box
def sphere(name='Sphere',radius=1,at=(0,0,0),color='#b8c4d0',**kw):
    return add('UvSphere',name,radius*2,at,color,**kw)
def cylinder(name='Cylinder',radius=1,height=2,at=(0,0,0),color='#b8c4d0',**kw):
    return add('Cylinder',name,(2*radius,2*radius,height),at,color,**kw)
def mesh(name,vertices,faces,color='#b8c4d0',**kw):
    return step('mesh',name=name,vertices=vertices,faces=faces,color=color,**kw)
def ring(name,count,radius,z,size,color='#b8c4d0',**kw):
    if not 1<=count<=256: raise ValueError('ring count must be 1 to 256')
    for i in range(count):
        a=math.tau*i/count
        box(name+str(i),size,(radius*math.cos(a),radius*math.sin(a),z),color,rotation=(0,0,360*i/count),**kw)
