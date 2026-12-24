"""Demo Downtify server for tests: invented music, silent audio, loopback only."""
import json, hashlib, io, wave, re, sys
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from urllib.parse import urlsplit
from PIL import Image
INFO={'product':'Downtify','name':'Home server','server_id':'demo','api_version':1,'version':'3.16.1','capabilities':{'pairing':True}}
h=lambda s:hashlib.md5(s.encode()).hexdigest()[:12]
T=[]
for i,(t,ar,al) in enumerate([('Paper Lanterns','Northern Harbor','Paper Lanterns'),('Glasshouse','Vela Moreau','Static Garden'),('Copper Sky','The Tin Orchard','Copper Sky')]):
    T.append(dict(id=h(t),file=f'{ar}/{t}.wav',title=t,artist=ar,artists=[ar],album=al,album_artist=ar,album_id=h(al),artist_id=h(ar),track_number=1,year='2026',duration=240,codec='pcm',bitrate=64000,size=1920000,added=1798000000-i,has_cover=True,playlists=[]))
b=io.BytesIO(); w=wave.open(b,'wb'); w.setnchannels(1); w.setsampwidth(1); w.setframerate(8000); w.writeframes(b'\x80'*8000*240); w.close(); WAV=b.getvalue()
def cover(i):
    o=io.BytesIO(); Image.new('RGB',(300,300),[(200,90,50),(60,160,120),(180,120,40)][i%3]).save(o,'JPEG'); return o.getvalue()
class H(BaseHTTPRequestHandler):
    protocol_version='HTTP/1.1'
    def out(self,b,ct,st=200,**hd):
        self.send_response(st); self.send_header('Content-Type',ct); self.send_header('Content-Length',str(len(b)))
        for k,v in hd.items(): self.send_header(k.replace('_','-'),v)
        self.end_headers(); self.wfile.write(b)
    def js(self,p,st=200): self.out(json.dumps(p).encode(),'application/json',st)
    def do_GET(self):
        p=urlsplit(self.path).path
        r={'/api/server/info':INFO,'/api/auth/status':{'signed_in':True,'user':{'username':'demo'}},'/api/v1/library':{'cursor':1,'full':True,'tracks':T},'/api/v1/playlists':[],'/api/v1/likes':{'track_ids':[]}}.get(p)
        if r is not None: return self.js(r)
        if p.endswith('/cover'): return self.out(cover([t['id'] for t in T].index(p.split('/')[4])),'image/jpeg')
        if p.endswith('/stream'):
            m=re.match(r'bytes=(\d+)-(\d*)',self.headers.get('Range',''))
            if not m: return self.out(WAV,'audio/wav',Accept_Ranges='bytes')
            a=int(m[1]); z=int(m[2]) if m[2] else len(WAV)-1
            return self.out(WAV[a:z+1],'audio/wav',206,Accept_Ranges='bytes',Content_Range=f'bytes {a}-{z}/{len(WAV)}')
        self.js({'detail':'not found'},404)
    def do_POST(self):
        d=json.loads(self.rfile.read(int(self.headers.get('Content-Length',0))) or b'{}')
        if self.path=='/api/v1/sign': return self.js({'urls':[i['path']+'?sig=demo' for i in d['items']]})
        self.js({})
if __name__=='__main__': ThreadingHTTPServer(('127.0.0.1',18453),H).serve_forever()
