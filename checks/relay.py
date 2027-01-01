import json,secrets,sys,urllib.request,asyncio,websockets
host='ruforma-mcp.'+sys.argv[1]+'.workers.dev'
key=secrets.token_hex(20)
def call():
 r=urllib.request.urlopen(urllib.request.Request('https://'+host+'/mcp/'+key,data=json.dumps(dict(jsonrpc="2.0",id=1,method='tools/call',params=dict(name='get_scene',arguments={}))).encode(),headers={'User-Agent':'RuFormaStudio/1.0.45','Content-Type':'application/json','Accept':'application/json, text/event-stream'}),timeout=12)
 return json.load(r)['result']['content'][0]['text']
async def test():
 async with websockets.connect('wss://'+host+'/app',additional_headers={'Authorization':'Bearer '+key},open_timeout=8) as w:
  t=asyncio.create_task(asyncio.to_thread(call))
  m=json.loads(await asyncio.wait_for(w.recv(),8))
  assert m['tool']=='get_scene'
  await w.send(json.dumps(dict(id=m['id'],ok=True,text='scene ok')))
  assert await t=='scene ok'
  print(host,'passed')
asyncio.run(test())
