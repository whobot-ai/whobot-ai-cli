"""Run HTTP + MCP and phone CSV acceptance tests with installed models."""
import base64, csv, io, json, os, subprocess, tempfile, urllib.request, urllib.error
from pathlib import Path

bin = os.environ.get('WHOBOT_BIN','target/release/whobot-ai')
wav = (Path(os.environ['WHOBOT_AI_HOME'])/'samples/zh.wav').read_bytes()
dataset='name,手机号\r\n"甲,一",13800138000\r\n乙,+86 13800138000\r\n丙,+44 20 7946 0958\r\n丁,123\r\n'
def phone(op,*args):
    result=subprocess.check_output([bin,'phone',op,'-',*args],input=dataset.encode()).decode()
    return list(csv.DictReader(io.StringIO(result)))
assert phone('batch')[0]['prefix_carrier']=='中国移动'
assert phone('normalize')[2]['e164']=='+442079460958'
assert phone('validate')[-1]['valid']=='false'
assert [x['name'] for x in phone('dedup')]==['甲,一','丙','丁']
assert [x['手机号'] for x in phone('mask')]==['138****8000','138****8000','+44****958','****']
assert sum(int(x['count']) for x in phone('stats'))==4
print('phone OK')
server=subprocess.Popen([bin,'serve','--port','0'],stderr=subprocess.PIPE,env=dict(os.environ,WHOBOT_API_KEY='test-only'))
try:
    addr=server.stderr.readline().decode().strip()
    def request(path,data=None,ct='application/json',auth=True):
        if isinstance(data,dict):data=json.dumps(data).encode()
        h={'Content-Type':ct}
        if auth:h['Authorization']='Bearer test-only'
        with urllib.request.urlopen(urllib.request.Request(addr+path,data,headers=h),timeout=70) as r:
            if r.headers.get_content_type()=='audio/wav':return r.read()
            return json.load(r)
    try:request('/health',auth=False);raise AssertionError
    except urllib.error.HTTPError as e:assert e.code==401
    assert request('/health')['status']=='ok'
    assert request('/v1/models')['data']
    assert request('/v1/phone',{'number':'13800138000'})['city']=='北京'
    a=request('/v1/embeddings',{'input':['你好','再见']})['data']
    assert len(a)==2 and len(a[0]['embedding'])==1024 and a[0]['embedding']!=a[1]['embedding']
    print('HTTP phone + embeddings OK')
    answer=request('/v1/chat/completions',{'messages':[{'role':'system','content':'用中文简短回答'},{'role':'user','content':'你好'}],'max_tokens':32})
    print(answer['choices'][0]['message']['content'])
    voice=request('/v1/audio/speech',{'input':'你好，欢迎使用语音助手。','response_format':'wav'})
    assert voice.startswith(b'RIFF')
    form=b'--wbt\r\nContent-Disposition: form-data; name="file"; filename="a.wav"\r\nContent-Type: audio/wav\r\n\r\n'+voice+b'\r\n--wbt\r\nContent-Disposition: form-data; name="model"\r\n\r\nsensevoice\r\n--wbt--\r\n'
    transcript=request('/v1/audio/transcriptions',form,'multipart/form-data; boundary=wbt')
    print('HTTP audio',transcript)
    assert '欢迎' in transcript['text']
finally:
    server.terminate();server.wait()
p=subprocess.Popen([bin,'mcp'],stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True)
def rpc(method,params,i=1):
    msg={'jsonrpc':'2.0','method':method,'params':params}
    if i is not None:msg['id']=i
    print(json.dumps(msg),file=p.stdin,flush=True)
    if i is not None:return json.loads(p.stdout.readline())['result']
try:
    assert rpc('initialize',{'protocolVersion':'2025-06-18'})['capabilities']['tools']=={}
    rpc('notifications/initialized',{},None)
    tools=rpc('tools/list',{})['tools']
    assert len(tools)==6
    for i,(name,args) in enumerate([('phone',{'number':'13800138000'}),('models',{}),('llm',{'input':'说你好'}),('tts',{'input':'你好，欢迎使用语音助手。'}),('embed',{'input':'北京'}),('asr',{'audio':base64.b64encode(wav).decode()})],2):
        r=rpc('tools/call',{'name':name,'arguments':args},i)
        assert not r.get('isError'),r
        print(name,str(r)[:90])
finally:
    p.stdin.close()
    p.wait(timeout=10)
print('ALL OK')
