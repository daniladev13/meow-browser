'use strict'
function webURL(raw){
 if(typeof raw!=='string'||raw.length>32768)return ''
 try{
  const u=new URL(raw)
  if(!['https:','http:'].includes(u.protocol)||u.username||u.password)return ''
  return u.href
 }catch{return ''}
}
function engineURL(raw){
 if(typeof raw!=='string'||raw.length>8192)return ''
 if(/^(meow:\/\/(engine|js))(#[^\s]*)?$/.test(raw))return raw
 return webURL(raw)
}
function shortcut(input){
 if(input.type!=='keyDown'||input.isAutoRepeat)return ''
 const k=input.key.toLowerCase()
 if(input.alt)return ({arrowleft:'back',arrowright:'forward',d:'address'})[k]||''
 if(k==='f5')return 'reload'
 if(!(input.control||input.meta))return ''
 if(k==='tab')return input.shift?'previous':'next'
 if(input.shift)return k==='t'?'reopen':''
 return ({l:'address',t:'new',w:'close',r:'reload'})[k]||''
}
module.exports={webURL,engineURL,shortcut}
