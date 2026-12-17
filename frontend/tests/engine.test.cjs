'use strict'
const test=require('node:test'),assert=require('node:assert/strict'),{spawn}=require('node:child_process'),{createInterface}=require('node:readline'),http=require('node:http'),path=require('node:path')
const {engineURL}=require('../electron/policy.cjs')
test('Only engine pages and credentialless HTTP(S) cross the bridge',()=>{
 for(const raw of ['meow://settings','javascript:alert(1)','file:///tmp/test','https://a:b@example.org','data:text/html,hi','meow://js/extra'])assert.equal(engineURL(raw),'')
 assert.equal(engineURL('meow://engine'),'meow://engine');assert.equal(engineURL('meow://js'),'meow://js')
 assert.equal(engineURL('https://example.org'),'https://example.org/')
})
test('Rust display lists, page loading, JS and tab generations', {timeout:20000},async t=>{
 const exe=process.env.MEOW_ENGINE||path.resolve(__dirname,'../../target/debug',process.platform==='win32'?'MeowEngine.exe':'MeowEngine')
 const child=spawn(exe,['--meow-engine-host'],{stdio:['pipe','pipe','inherit'],windowsHide:true})
 t.after(()=>child.kill())
 const lines=createInterface({input:child.stdout})
 const messages=[];let wake
 lines.on('line',line=>{messages.push(JSON.parse(line));wake?.()})
 const wait=async predicate=>{
  const deadline=Date.now()+8000
  while(Date.now()<deadline){
   const i=messages.findIndex(predicate);if(i>=0)return messages.splice(i,1)[0]
   await new Promise(r=>{wake=r;setTimeout(r,50)})
  }
  assert.fail('Timed out waiting for engine: '+messages.map(m=>m.type+':'+(m.title||'')).slice(-10).join(','))
 }
 const write=msg=>child.stdin.write(JSON.stringify(msg)+'\n')
 assert.equal((await wait(m=>m.type==='ready')).protocol,1)
 write({type:'viewport',width:800,height:600})
 write({type:'show',id:1,url:'meow://engine',live:[1],epoch:1})
 let f=await wait(m=>m.type==='frame'&&m.epoch===1&&m.meshes.length)
 assert.deepEqual(f.size,[800,600])
 assert.ok(f.meshes.every(m=>Buffer.from(m.vertices,'base64').length%20===0&&Buffer.from(m.indices,'base64').length%4===0))
 assert.ok(f.set.some(d=>Buffer.from(d.data,'base64').length===d.size[0]*d.size[1]*4))
 const srv=http.createServer((req,res)=>{res.setHeader('Content-Type','text/html');res.end('<html><head><title>Local fixture</title></head><body><h1>Meow Engine</h1><a href="/next">Next</a><script>document.title="SCRIPT EXECUTED"</script></body></html>')})
 t.after(()=>srv.close())
 await new Promise((r,j)=>{srv.once('error',j);srv.listen(0,'127.0.0.1',r)})
 const url='http://127.0.0.1:'+srv.address().port+'/'
 write({type:'show',id:2,url,live:[1,2],epoch:2})
 f=await wait(m=>m.type==='frame'&&m.epoch===2&&m.title==='Local fixture'&&!m.loading)
 assert.equal(f.url,url);assert.ok(f.meshes.length)
 write({type:'show',id:3,url:'meow://js',live:[1,2,3],epoch:3})
 f=await wait(m=>m.type==='frame'&&m.epoch===3&&m.title==='Счётчик · 0')
 assert.ok(f.meshes.length)
 write({type:'show',id:1,url:'meow://engine',live:[1,2,3],epoch:4})
 f=await wait(m=>m.type==='frame'&&m.epoch===4&&m.id===1&&m.meshes.length)
 assert.equal(f.url,'meow://engine')
 write({type:'quit'});child.stdin.end()
 await new Promise((resolve,reject)=>{child.once('exit',code=>code===0?resolve():reject(Error('Engine exit '+code)))})
})
