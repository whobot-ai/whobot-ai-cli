"""Linux CPU benchmark. Run from project root after installing models."""
import json, os, statistics, subprocess, sys, tempfile, time
from pathlib import Path

exe = Path('target/release/whobot-ai').resolve()
root = Path(os.environ['WHOBOT_AI_HOME'])
sample = root/'samples/zh.wav'
long = root/'samples/60.wav'
subprocess.run(['ffmpeg','-v','error','-y','-stream_loop','-1','-i',sample,'-t','60',long],check=True)

def measure(name, args, count=5):
    if len(sys.argv)>1 and name not in sys.argv[1:]: return
    times, mem = [], []
    for i in range(count):
        with tempfile.TemporaryFile() as out, tempfile.TemporaryFile() as err:
            start=time.monotonic()
            p=subprocess.Popen([exe,*args],stdout=out,stderr=err,stdin=subprocess.DEVNULL)
            _,status,r=os.wait4(p.pid,0)
            p.returncode=os.waitstatus_to_exitcode(status)
            times.append(round(time.monotonic()-start,4))
            mem.append(round(r.ru_maxrss/1024,1))
            err.seek(0)
            log=err.read().decode(errors='replace')
            if p.returncode:
                print(name,'ERROR',log[-500:],flush=True)
                return
            out.seek(0)
            result=out.read().decode(errors='replace')
            if name in ('tts','tts17','melo'):
                print(subprocess.check_output(['ffprobe','-v','error','-show_entries','stream=duration','-of','csv=p=0',args[-1]],text=True).strip(),flush=True)
                Path(args[-1]).unlink()
            if name in ('llm','tts','tts17'):
                print([x for x in log.splitlines() if ' eval time' in x or 'output audio =' in x],flush=True)
    print(json.dumps(dict(name=name,median=statistics.median(times),p95=sorted(times)[int(.95*count-.01)],max=max(times),rss=max(mem),text=result[:85]),ensure_ascii=False),flush=True)

measure('help',['--help'],50)
measure('phone',['phone','13800138000'],50)
for t in ('1','2','4'):
    measure('60s-'+t,['asr',long,'-t',t])
for m in ('sensevoice','whisper','funasr','cohere-nano','cohere'):
    measure(m,['asr',sample,'-m',m,'-t','4'])
measure('llm',['llm','请从一数到一百，每个数都用中文写出来。','-n','128','--perf'])
with tempfile.TemporaryDirectory() as tmp:
    measure('melo',['tts','-m','melo','你好，欢迎使用语音助手。','-o',Path(tmp)/'voice.wav'])
    measure('tts',['tts','你好，欢迎使用语音助手。','-o',Path(tmp)/'voice.wav'])
    measure('tts17',['tts','-m','qwen3-tts','你好，欢迎使用语音助手。','-o',Path(tmp)/'voice.wav'])

if len(sys.argv)==1 or 'first' in sys.argv[1:]:
    timings=[]
    for _ in range(5):
        start=time.monotonic()
        p=subprocess.Popen([exe,'llm','一句话介绍北京','-n','40'],stdout=subprocess.PIPE)
        while True:
            b=p.stdout.read(1)
            if not b: raise RuntimeError('empty answer')
            if not b.isspace():break
        timings.append(round(time.monotonic()-start,4))
        p.communicate()
        assert p.returncode==0
    print('first output seconds',timings,statistics.median(timings))
