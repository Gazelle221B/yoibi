// The development harbour serves a static build and a loopback-only signalling
// relay on the same origin. No public listeners, content logs or persistent rooms.
import { createServer } from 'node:http';
import { createReadStream } from 'node:fs';
import { stat, realpath } from 'node:fs/promises';
import { fileURLToPath, pathToFileURL } from 'node:url';
import { join, relative, isAbsolute, extname, sep } from 'node:path';
import { attachRelay } from './relay.mjs';
const TYPES = new Map(Object.entries({
  '.html':'text/html; charset=utf-8','.css':'text/css; charset=utf-8',
  '.js':'text/javascript; charset=utf-8','.mjs':'text/javascript; charset=utf-8',
  '.wasm':'application/wasm','.json':'application/json; charset=utf-8','.png':'image/png',
  '.woff2':'font/woff2','.txt':'text/plain; charset=utf-8','.ogg':'audio/ogg',
  '.mp4':'video/mp4','.svg':'image/svg+xml','.webp':'image/webp','.pak':'application/octet-stream',
}));
function range(value, size) {
  if (!value) return [0, size - 1];
  const m = /^bytes=(\d*)-(\d*)$/.exec(value);
  if (!m || !m[1] && !m[2]) return;
  const start = m[1] ? Number(m[1]) : Math.max(0, size - Number(m[2]));
  const end = m[1] && m[2] ? Math.min(Number(m[2]), size-1) : size-1;
  if (start <= end && start < size) return [start,end];
}
export async function harbour({port=0, folder=fileURLToPath(new URL('../dist/',import.meta.url))} = {}) {
  const root = await realpath(folder);
  const server = createServer(async (req,res) => {
    const {port} = server.address();
    const host = req.headers.host;
    const deny = (status=404) => res.writeHead(status).end();
    if (!['localhost:'+port,'127.0.0.1:'+port].includes(host)) return deny(403);
    // Isolate the three SDK runtimes on the other *loopback* site. Only this
    // document may be embedded, and only by the game on the matching port.
    const companion = req.url === '/companion.html';
    const other = 'http://' + (host === 'localhost:'+port ? '127.0.0.1' : 'localhost') + ':' + port;
    const frame = companion ? "frame-src 'none'; frame-ancestors "+other :
      "frame-ancestors 'none'; frame-src "+other+"/companion.html";
    const policy = "default-src 'none'; script-src 'self' 'wasm-unsafe-eval' blob:; style-src 'self'; " +
      "font-src 'self'; connect-src 'self' ws://" + host + (companion ? "" : " wss:") +
      "; img-src 'self' data:; media-src 'self'; worker-src 'self' blob:; object-src 'none'; " +
      frame + "; base-uri 'none'; form-action 'none'";
    for (const [name,value] of Object.entries({
      'Cross-Origin-Opener-Policy':'same-origin',
      'Cross-Origin-Embedder-Policy':'require-corp',
      'Cross-Origin-Resource-Policy':companion?'cross-origin':'same-origin',
      'Content-Security-Policy':policy,
      'Referrer-Policy':'no-referrer',
      'X-Content-Type-Options':'nosniff',
      'Cache-Control':'no-cache'
    })) res.setHeader(name,value);
    if (req.method!=='GET' && req.method!=='HEAD') return deny(405);
    try {
      let name = decodeURIComponent(new URL(req.url,'http://'+host).pathname);
      if (name === '/') name='/index.html';
      const type=TYPES.get(extname(name));
      if (!type || !/^\/[\w./-]+$/.test(name) || name.includes('..') || name.includes('/.')) return deny();
      const file=await realpath(join(root,name));
      const path=relative(root,file);
      if (!path || path==='..' || path.startsWith('..'+sep) || isAbsolute(path)) return deny();
      const meta=await stat(file);
      if (!meta.isFile()) return deny();
      const size=meta.size, bytes=range(req.headers.range,size);
      res.setHeader('Accept-Ranges','bytes');
      if (!bytes) { res.setHeader('Content-Range','bytes */'+size); return deny(416); }
      const [start,end]=bytes;
      if (req.headers.range) {res.statusCode=206;res.setHeader('Content-Range','bytes '+start+'-'+end+'/'+size);}
      res.setHeader('Content-Type',type);
      res.setHeader('Content-Length',end-start+1);
      if (req.method==='HEAD') return res.end();
      const s=createReadStream(file,{start,end});
      s.on('error',()=>res.destroy());
      res.on('close',()=>s.destroy());
      s.pipe(res);
    } catch {deny();}
  });
  const relay = attachRelay(server);
  await new Promise((resolve,reject)=>server.once('error',reject).listen(port,'127.0.0.1',resolve));
  return {
    origin:'http://127.0.0.1:'+server.address().port,
    async close(){relay.close();server.closeAllConnections();await new Promise(resolve=>server.close(resolve));}
  };
}
if (import.meta.url===pathToFileURL(process.argv[1] ?? '').href){
  const port=Number(process.env.PORT || process.argv[2] || 7319);
  const app=await harbour({port});
  console.log('YOIBI  ·  '+app.origin);
  const quit=()=>app.close().then(()=>process.exit());
  process.on('SIGINT',quit);process.on('SIGTERM',quit);
}
