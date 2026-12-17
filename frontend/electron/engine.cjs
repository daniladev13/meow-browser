'use strict'
const {spawn}=require('node:child_process')
const path=require('node:path')
// One display host shared by all tabs. Never pass arbitrary executable paths or URLs as arguments.
class Engine {
 constructor(send,fail){this.send=send;this.fail=fail;this.child=null;this.pending=''}
 start(){
  if(this.child&&!this.child.killed)return true
  const executable=path.join(__dirname,'..','engine',process.platform==='win32'?'MeowEngine.exe':'MeowEngine')
  const child=spawn(executable,['--meow-engine-host'],{stdio:['pipe','pipe','ignore'],windowsHide:true})
  this.child=child;this.pending=''
  this.send({type:'engine_reset'})
  const dead=reason=>{
   if(this.child!==child)return
   this.child=null;this.pending='';child.kill();this.fail(reason)
  }
  child.on('error',()=>dead('Не удалось запустить MeowEngine. Проверьте комплект файлов.'))
  child.on('exit',()=>dead('Процесс MeowEngine завершился. Повторите загрузку.'))
  child.stdin.on('error',()=>dead('Связь с MeowEngine потеряна.'))
  child.stdout.setEncoding('utf8')
  child.stdout.on('data',chunk=>{
   if(this.child!==child)return
   this.pending+=chunk
   if(this.pending.length>64*1024*1024){dead('Превышен предел сообщения движка.');return}
   let end
   while((end=this.pending.indexOf('\n'))>=0){
    const line=this.pending.slice(0,end);this.pending=this.pending.slice(end+1)
    try{
     const msg=JSON.parse(line)
     if(['ready','frame','loading','address','navigate'].includes(msg.type))this.send(msg)
    }catch{dead('Некорректный ответ движка.');return}
   }
  })
  return true
 }
 write(data){
  if(!this.child||this.child.killed)return false
  const stream=this.child.stdin
  // Navigation is retained by main, but input is discarded during backpressure.
  if(stream.writableLength>256*1024&&data.type==='input')return false
  if(stream.writableLength>1024*1024){this.stop();this.fail('Движок не отвечает.');return false}
  const line=JSON.stringify(data)+'\n'
  if(Buffer.byteLength(line)>65536)return false
  stream.write(line);return true
 }
 stop(){
  const child=this.child;this.child=null;this.pending=''
  if(child){child.stdin.end();child.kill()}
 }
}
module.exports={Engine}
