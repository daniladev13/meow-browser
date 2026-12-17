'use strict'
const {contextBridge,ipcRenderer}=require('electron')
contextBridge.exposeInMainWorld('meowDesktop',{
 windowsTitle:process.platform==='win32',
 caption:dark=>ipcRenderer.send('meow:caption',dark),
 show:(id,url,live,epoch)=>ipcRenderer.send('meow:show',id,url,live,epoch),
 viewport:(width,height)=>ipcRenderer.send('meow:viewport',width,height),
 input:event=>ipcRenderer.send('meow:input',event),
 resetEngine:()=>ipcRenderer.send('meow:reset-engine'),
 reload:()=>ipcRenderer.send('meow:reload'),
 listen:callback=>ipcRenderer.on('meow:event',(_event,message)=>callback(message))
})
