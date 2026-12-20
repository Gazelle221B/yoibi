// Copy only image and colour chunks into the public package. The compressed
// pixel data remains byte-for-byte identical to the generated masters.
import { readFile,writeFile } from 'node:fs/promises';
import { resolve } from 'node:path';
const studio=process.argv[2];
if(!studio)throw Error('Pass the folder with the three painting masters');
for (const name of ['inn','flight','stamp']){
  const data=await readFile(resolve(studio,name+'.png'));
  if (data.toString('hex',0,8)!=='89504e470d0a1a0a') throw Error('Expected PNG');
  const chunks=[data.subarray(0,8)],pixels=[];
  for(let i=8;i<data.length;){
    const n=data.readUInt32BE(i),type=data.toString('ascii',i+4,i+8);
    if(n+12>data.length-i)throw Error('Bad PNG chunk');
    if(['IHDR','IDAT','IEND','sRGB','gAMA','cHRM','PLTE','tRNS'].includes(type)){
      chunks.push(data.subarray(i,i+n+12));
      if(type==='IDAT')pixels.push(data.subarray(i,i+n+12));
    }
    i+=n+12;
  }
  const out=Buffer.concat(chunks);
  const dest=resolve('assets/plates',name+'.png');
  if(!pixels.length||!out.includes(Buffer.concat(pixels)))throw Error('Image data changed');
  await writeFile(dest,out);
  console.log(name, data.length, out.length, 'identical IDAT');
}
