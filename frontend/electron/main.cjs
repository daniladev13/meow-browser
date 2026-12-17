'use strict'
const {app,BrowserWindow,Menu,ipcMain,session}=require('electron')
const path=require('node:path')
const {pathToFileURL}=require('node:url')
const {engineURL,shortcut}=require('./policy.cjs')
const {Engine}=require('./engine.cjs')
const local=file=>path.join(__dirname,'..','web',file)
const entry=pathToFileURL(local('index.html')).href
const guide=pathToFileURL(local('guide.html')).href
const isolation={nodeIntegration:false,contextIsolation:true,sandbox:true,webSecurity:true,webviewTag:false}
let win,current=null,viewport={width:1024,height:720}
function send(data){if(win&&!win.isDestroyed())win.webContents.send('meow:event',data)}
const engine=new Engine(msg=>{
 // Texture deltas are ordered across frames, even when the active tab changes.
 if(msg.type==='frame'||msg.type==='ready'||msg.type==='engine_reset'){send(msg);return}
 if(current&&msg.epoch===current.epoch&&msg.id===current.id){
  if(msg.type==='address'&&engineURL(msg.url))current.url=msg.url
  send(msg)
 }
},reason=>{if(current)send({type:'failed',id:current.id,epoch:current.epoch,reason})})
function keybindings(wc){
 wc.on('before-input-event',(e,input)=>{
  const value=shortcut(input)
  if(value){e.preventDefault();win.webContents.focus();send({type:'command',value})}
 })
}
function trusted(e){return !!win&&!win.isDestroyed()&&e.sender===win.webContents&&e.senderFrame===win.webContents.mainFrame&&e.senderFrame.url===entry}
function show(){
 if(!current)return
 if(!engine.child){engine.start();engine.write({type:'viewport',...viewport})}
 engine.write({type:'show',...current})
}
ipcMain.on('meow:show',(e,id,raw,live,epoch)=>{
 if(!trusted(e)||!Number.isSafeInteger(id)||!Number.isSafeInteger(epoch)||!Array.isArray(live)||live.length>512||!live.includes(id)||!live.every(Number.isSafeInteger))return
 const url=engineURL(raw)
 current={id,url,live,epoch}
 if(url)show()
 else if(engine.child)engine.write({type:'show',...current})
})
ipcMain.on('meow:viewport',(e,width,height)=>{
 if(!trusted(e)||!Number.isFinite(width)||!Number.isFinite(height))return
 viewport={width:Math.max(1,Math.min(2560,Math.round(width))),height:Math.max(1,Math.min(1600,Math.round(height)))}
 if(engine.child)engine.write({type:'viewport',...viewport})
})
ipcMain.on('meow:input',(e,p)=>{
 if(!trusted(e)||!current?.url||!p||!['move','button','leave','wheel','key','text'].includes(p.kind))return
 if(p.epoch!==current.epoch)return
 const input={type:'input',epoch:current.epoch,kind:p.kind}
 for(const field of ['x','y'])if(Number.isFinite(p[field]))input[field]=Math.max(-8000,Math.min(8000,p[field]))
 for(const field of ['ctrl','shift','alt','down'])input[field]=p[field]===true
 input.button=[0,1,2].includes(p.button)?p.button:0
 input.key=typeof p.key==='string'?p.key.slice(0,32):''
 input.text=typeof p.text==='string'?p.text.slice(0,1024):''
 engine.write(input)
})
ipcMain.on('meow:reload',e=>{if(!trusted(e)||!current?.url)return;if(engine.child)engine.write({type:'reload'});else show()})
ipcMain.on('meow:reset-engine',e=>{if(trusted(e)&&current?.url){engine.stop();show()}})
const windowsTitle=process.platform==='win32'
function overlay(dark){
 return {color:dark?'#263345':'#e4edf8',symbolColor:dark?'#f4f5fa':'#191919',height:46}
}
let night=false
ipcMain.on('meow:caption',(e,dark)=>{
 if(!trusted(e)||!windowsTitle||typeof dark!=='boolean'||night===dark)return
 night=dark;win.setTitleBarOverlay(overlay(dark))
})
function createWindow(){
 win=new BrowserWindow({width:1360,height:860,minWidth:490,minHeight:410,show:false,title:'Meow',
  ...(windowsTitle?{titleBarStyle:'hidden',titleBarOverlay:overlay(false)}:{}),
  icon:local('meow.png'),backgroundColor:'#ffffff',autoHideMenuBar:true,
  webPreferences:{...isolation,preload:path.join(__dirname,'preload.cjs')}})
 win.webContents.on('will-navigate',e=>e.preventDefault())
 win.webContents.setWindowOpenHandler(({url})=>{
  if(url===guide){
   const help=new BrowserWindow({width:1060,height:800,parent:win,webPreferences:isolation})
   help.webContents.setWindowOpenHandler(()=>({action:'deny'}))
   help.webContents.on('will-navigate',e=>e.preventDefault())
   help.loadFile(local('guide.html'))
  }
  return {action:'deny'}
 })
 keybindings(win.webContents)
 win.on('close',()=>engine.stop())
 win.on('closed',()=>{win=null})
 win.once('ready-to-show',()=>win.show())
 win.loadFile(local('index.html'))
}
app.setName('Meow')
app.commandLine.appendSwitch('disable-background-networking')
app.whenReady().then(()=>{
 Menu.setApplicationMenu(null)
 const shell=session.defaultSession
 shell.setPermissionRequestHandler((_wc,_p,respond)=>respond(false))
 shell.setPermissionCheckHandler(()=>false)
 shell.on('will-download',e=>e.preventDefault())
 // Chromium is only the local interface and GPU presentation backend.
 shell.webRequest.onBeforeRequest({urls:['http://*/*','https://*/*','ws://*/*','wss://*/*']},(_details,cb)=>cb({cancel:true}))
 createWindow()
})
app.on('window-all-closed',()=>app.quit())
