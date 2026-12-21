// Only the compressed, temporary Pages fixture is served. No relay server.
import { createServer } from 'node:http';
import { gzipSync } from 'node:zlib';
import { readFile, stat } from 'node:fs/promises';
import { createReadStream } from 'node:fs';
import { extname, join } from 'node:path';

const mime={
  '.js':'text/javascript','.wasm':'application/wasm','.json':'application/json',
  '.html':'text/html; charset=utf-8','.css':'text/css','.png':'image/png',
  '.mp4':'video/mp4','.ogg':'audio/ogg','.woff2':'font/woff2','.svg':'image/svg+xml',
};
export async function serve(root) {
  const server=createServer(async(req,res)=>{
    const deny=()=>res.writeHead(404).end();
    if(req.method!=='GET'||req.headers.host!=='127.0.0.1:'+server.address().port)return deny();
    try {
      const {pathname}=new URL(req.url,'http://127.0.0.1');
      if(!/^\/yoibi\/[a-zA-Z0-9_.\/-]*$/.test(pathname)||pathname.includes('..'))return deny();
      const path=join(root,pathname.slice(7)||'index.html'),type=mime[extname(path)];
      if(!type)return deny();
      const info=await stat(path);
      if(!info.isFile())return deny();
      const headers={'Content-Type':type,'Accept-Ranges':'bytes','Cache-Control':'max-age=600',
        'Last-Modified':info.mtime.toUTCString(),'ETag':'"'+info.size+'-'+Math.floor(info.mtimeMs)+'"'};
      if(req.headers['if-none-match']===headers.ETag)return res.writeHead(304,headers).end();
      const range=req.headers.range?.match(/^bytes=(\d+)-(\d*)$/);
      if(!range&&/\.(?:js|json|css|wasm|svg|html)$/.test(path)&&req.headers['accept-encoding']?.includes('gzip')){
        const data=gzipSync(await readFile(path),{level:3});
        return res.writeHead(200,{...headers,'Content-Encoding':'gzip','Content-Length':data.length}).end(data);
      }
      const start=range?Number(range[1]):0,end=range?.[2]?Math.min(Number(range[2]),info.size-1):info.size-1;
      if(!Number.isSafeInteger(start)||start>end)return res.writeHead(416).end();
      if(range)headers['Content-Range']='bytes '+start+'-'+end+'/'+info.size;
      res.writeHead(range?206:200,{...headers,'Content-Length':end-start+1});
      createReadStream(path,{start,end}).on('error',()=>res.destroy()).pipe(res);
    }catch{deny();}
  });
  await new Promise((ok,fail)=>{server.once('error',fail);server.listen(0,'127.0.0.1',ok);});
  return {base:new URL('http://127.0.0.1:'+server.address().port+'/yoibi/'),
    close(){server.close();server.closeAllConnections();}};
}
