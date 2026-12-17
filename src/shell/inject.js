(()=>{
 if(window.__meow)return;
 try{Object.defineProperty(window,'__meow',{value:1})}catch(e){}
 const post=o=>{try{window.ipc.postMessage(JSON.stringify(o))}catch(e){}};
 const isTop=window.top===window;
 // ---- сочетания клавиш: страница получает фокус, поэтому слушаем здесь ----
 if(isTop)addEventListener('keydown',e=>{
  const c=e.ctrlKey||e.metaKey,k=(e.key||'').toLowerCase();let v=null;
  if(c&&!e.altKey){
   if(k==='t'&&!e.shiftKey)v='newtab';else if(k==='w')v='closetab';else if(k==='l')v='focusaddr';
   else if(k==='r')v='reload';else if(k==='tab')v=e.shiftKey?'prevtab':'nexttab';else if(k==='j')v='downloads';
  }else if(e.key==='F5')v='reload';
  else if(e.key==='F6')v='focusaddr';
  else if(e.altKey&&e.key==='ArrowLeft')v='back';
  else if(e.altKey&&e.key==='ArrowRight')v='forward';
  if(v){e.preventDefault();e.stopPropagation();post({cmd:'key',v})}
 },true);
 // ---- SPA: адрес меняется без загрузки страницы ----
 if(isTop){
  const ping=()=>post({cmd:'loc'});
  for(const m of['pushState','replaceState']){const o=history[m];history[m]=function(){const r=o.apply(this,arguments);ping();return r}}
  addEventListener('popstate',ping);addEventListener('hashchange',ping);
 }
 // ---- watchdog: Rust пересоздаст WebView, если страница перестанет отвечать ----
 if(isTop){const beat=()=>post({cmd:'pong'});beat();setInterval(beat,1500)}
 if(location.protocol==='meow:'||location.hostname==='meow.localhost')return;
 // ---- приблизительная скорость загрузки для полосы прогресса ----
 const perf=()=>{
  const nav=performance.getEntriesByType('navigation')[0]||{};
  const res=performance.getEntriesByType('resource')||[];
  let bytes=Math.round(nav.transferSize||nav.encodedBodySize||0);
  for(const e of res)bytes+=Math.round(e.transferSize||e.encodedBodySize||0);
  const ms=Math.round(nav.duration||performance.now());
  post({cmd:'perf',bytes:Math.min(bytes,1<<30),ms:Math.min(ms,3_600_000)});
 };
 if(document.readyState==='loading')addEventListener('DOMContentLoaded',perf,{once:true});
 addEventListener('load',perf,{once:true});
 // ---- блокировка рекламы (дополнительно к блокировке навигации в Rust) ----
 const H=new Set(__BLOCKED__);
 const bad=u=>{try{let h=new URL(String(u),location.href).hostname.toLowerCase().replace(/\.$/,'');
  for(;;){if(H.has(h))return true;const i=h.indexOf('.');if(i<0)return false;const r=h.slice(i+1);if(r.indexOf('.')<0)return false;h=r}}catch(e){return false}};
 try{const f=window.fetch;window.fetch=function(i){const u=typeof i==='string'?i:(i&&i.url);if(u&&bad(u))return Promise.reject(new TypeError('Failed to fetch'));return f.apply(this,arguments)}}catch(e){}
 try{const o=XMLHttpRequest.prototype.open,s=XMLHttpRequest.prototype.send;
  XMLHttpRequest.prototype.open=function(m,u){this.__b=bad(u);return o.apply(this,arguments)};
  XMLHttpRequest.prototype.send=function(){if(this.__b){const x=this;setTimeout(()=>{try{x.dispatchEvent(new Event('error'));x.dispatchEvent(new Event('loadend'))}catch(e){}});return}return s.apply(this,arguments)}}catch(e){}
 try{const b=navigator.sendBeacon;navigator.sendBeacon=function(u){return bad(u)?false:b.apply(this,arguments)}}catch(e){}
 for(const [C,a] of[[HTMLScriptElement,'src'],[HTMLImageElement,'src'],[HTMLIFrameElement,'src'],[HTMLLinkElement,'href']]){
  try{const d=Object.getOwnPropertyDescriptor(C.prototype,a);if(d&&d.set)Object.defineProperty(C.prototype,a,{...d,set(v){if(bad(v))return;d.set.call(this,v)}})}catch(e){}
 }
 try{const sa=Element.prototype.setAttribute;Element.prototype.setAttribute=function(n,v){
  if((n==='src'||n==='href')&&/^(SCRIPT|IMG|IFRAME|LINK)$/.test(this.tagName)&&bad(v))return;return sa.apply(this,arguments)}}catch(e){}
 const hit=n=>n&&n.nodeType===1&&/^(SCRIPT|IMG|IFRAME)$/.test(n.tagName)&&n.src&&bad(n.src);
 try{for(const m of['appendChild','insertBefore']){const o=Node.prototype[m];Node.prototype[m]=function(n){return hit(n)?n:o.apply(this,arguments)}}}catch(e){}
 try{new MutationObserver(ms=>{for(const m of ms)for(const n of m.addedNodes)if(hit(n))n.remove()}).observe(document,{childList:true,subtree:true})}catch(e){}
 // ---- косметические правила: прячем пустые рекламные блоки ----
 try{const css=new CSSStyleSheet();css.replaceSync(
  'ins.adsbygoogle,.adsbygoogle,amp-ad,[id^="google_ads_"],[id^="div-gpt-ad"],[data-google-query-id],[data-ad-slot],'+
  'iframe[src*="doubleclick.net"],iframe[src*="googlesyndication.com"],.ad-banner,.ad-slot,.ad-container,.advertisement,'+
  '#ad-banner,.sponsored-ad,[id^="taboola-"],.OUTBRAIN,[id^="outbrain"]{display:none!important}');
  document.adoptedStyleSheets=[...document.adoptedStyleSheets,css]}catch(e){}
})();
