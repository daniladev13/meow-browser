(()=>{
 if(window.__meow)return;
 try{Object.defineProperty(window,'__meow',{value:1})}catch(e){}
 const post=o=>{try{window.ipc.postMessage(JSON.stringify(o))}catch(e){}};
 const isTop=window.top===window;
 // Подменённые функции должны выглядеть как встроенные: часть библиотек проверяет `fn.name`,
 // `fn.length` и `/native code/.test(fn.toString())`.
 const mask=(fn,orig)=>{
  try{
   Object.defineProperty(fn,'name',{value:orig.name,configurable:true});
   Object.defineProperty(fn,'length',{value:orig.length,configurable:true});
   Object.defineProperty(fn,'toString',{value:()=>Function.prototype.toString.call(orig),configurable:true,writable:true});
  }catch(e){}
  return fn;
 };
 // ---- сочетания клавиш: страница получает фокус, поэтому слушаем здесь ----
 if(isTop)addEventListener('keydown',e=>{
  const c=e.ctrlKey||e.metaKey,k=(e.key||'').toLowerCase();let v=null;
  if(c&&!e.altKey){
   if(k==='t')v=e.shiftKey?'reopen':'newtab';
   else if(k==='w')v='closetab';else if(k==='l')v='focusaddr';
   else if(k==='f')v='find';
   else if(k==='='||k==='+')v='zoomin';
   else if(k==='-'||k==='_')v='zoomout';
   else if(k==='0')v='zoomreset';
   else if(k==='r')v='reload';else if(k==='tab')v=e.shiftKey?'prevtab':'nexttab';else if(k==='j')v='downloads';
   else if(k==='h'&&!e.shiftKey)v='history';
   else if(k==='o'&&e.shiftKey)v='bookmarks';
   else if(k===','&&!e.shiftKey)v='settings';
   else if(k==='k'&&e.shiftKey)v='duplicate';
   else if(k==='d'&&!e.shiftKey)v='bookmark';
   else if(k==='i'&&e.shiftKey)v='devtools';
   else if(!e.shiftKey&&k.length===1&&k>='1'&&k<='9')v='tab:'+k;
  }else if(e.key==='F5')v='reload';
  else if(e.key==='F6')v='focusaddr';
  else if(e.key==='F12')v='devtools';
  else if(e.altKey&&e.key==='Home')v='home';
  else if(e.altKey&&e.key==='ArrowLeft')v='back';
  else if(e.altKey&&e.key==='ArrowRight')v='forward';
  if(v){
   e.preventDefault();e.stopPropagation();
   // Зажатая клавиша не должна открывать десятки вкладок; листать вкладки можно.
   if(e.repeat&&!['nexttab','prevtab','zoomin','zoomout'].includes(v))return;
   post({cmd:'key',v});
  }
 },true);
 const toolbarPage=(location.protocol==='meow:'||location.hostname==='meow.localhost')&&location.pathname.replace(/\/$/,'')==='/toolbar'
 if(isTop&&!toolbarPage)addEventListener('contextmenu',e=>{
  if(!e.isTrusted)return;
  const target=e.target instanceof Element?e.target:null;
  const link=target?.closest('a[href]')?.href||'';
  const image=target?.closest('img')?.currentSrc||'';
  const active=document.activeElement;
  let selection=String(window.getSelection?.()||'');
  if(active instanceof HTMLTextAreaElement||active instanceof HTMLInputElement&&['text','search','url','tel','password'].includes(active.type)){
   selection=active.value.slice(active.selectionStart||0,active.selectionEnd||0)
  }
  e.preventDefault();e.stopPropagation();
  post({cmd:'page-context',x:e.clientX,y:e.clientY,selection:selection.slice(0,4096),link:link.slice(0,4096),image:image.slice(0,4096)});
 },true);
 // ---- SPA: адрес меняется без загрузки страницы ----
 if(isTop){
  const ping=()=>post({cmd:'loc'});
  for(const m of['pushState','replaceState']){const o=history[m];history[m]=mask(function(){const r=o.apply(this,arguments);ping();return r},o)}
  addEventListener('popstate',ping);addEventListener('hashchange',ping);
 }
 // ---- watchdog: Rust пересоздаст WebView, если страница перестанет отвечать ----
 if(isTop){const beat=()=>post({cmd:'pong'});beat();setInterval(beat,1500)}
 if(location.protocol==='meow:'||location.hostname==='meow.localhost')return;
 // Close chrome popups when the active website is clicked outside their bounds.
 addEventListener('pointerdown',()=>post({cmd:'ui-dismiss'}),true);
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
 const hostOf=u=>{try{return new URL(String(u),location.href).hostname.toLowerCase().replace(/\.$/,'')}catch(e){return ''}};
 // Возвращает совпавший домен из списка (с учётом поддоменов) или ''.
 const match=h=>{
  while(h){
   if(H.has(h))return h;
   const i=h.indexOf('.');if(i<0)return '';
   const r=h.slice(i+1);if(r.indexOf('.')<0)return '';
   h=r;
  }
  return '';
 };
 const bad=u=>!!match(hostOf(u));
 // ---- заглушки: страницы вызывают ga()/gtag()/fbq() и ждут колбэки, даже если сам загрузчик заблокирован.
 // Без них код сайта падает с ReferenceError, а «анти-мерцание»/навигация по колбэку зависают. ----
 const noop=()=>{};
 const def=(n,v)=>{try{if(!(n in window))Object.defineProperty(window,n,{value:v,writable:true,configurable:true})}catch(e){}};
 const callback=o=>{try{const f=o&&(o.eventCallback||o.event_callback||o.hitCallback);if(typeof f==='function')setTimeout(f,0)}catch(e){}};
 const stubs={
  analytics(){
   const dl=window.dataLayer=window.dataLayer||[];
   if(Array.isArray(dl)&&!dl.__meow){
    try{
     Object.defineProperty(dl,'__meow',{value:1});
     const push=dl.push;
     dl.push=function(){for(const a of arguments)callback(a);return push.apply(this,arguments)};
    }catch(e){}
   }
   def('gtag',function(){for(const a of arguments)callback(a);try{dl.push(arguments)}catch(e){}});
   const ga=function(){for(const a of arguments){if(typeof a==='function')setTimeout(()=>{try{a({get:noop,set:noop,send:noop})}catch(e){}},0);else callback(a)}};
   ga.loaded=true;ga.q=[];ga.getAll=()=>[];ga.getByName=()=>undefined;
   def('ga',ga);def('GoogleAnalyticsObject','ga');def('_gaq',[]);def('google_tag_manager',{});
  },
  facebook(){
   const f=function(){};f.queue=[];f.loaded=true;f.version='2.0';f.push=f.callMethod=noop;
   def('fbq',f);def('_fbq',f);
  }
 };
 const kind=h=>/(^|\.)(googletagmanager|google-analytics)\.com$/.test(h)?'analytics':/(^|\.)facebook\.net$/.test(h)?'facebook':'';
 const denied=new WeakSet();
 // Ресурс заблокирован: сеть не трогаем, но страница должна «увидеть» завершение загрузки.
 const deny=(el,u)=>{
  const k=kind(match(hostOf(u)));
  if(k)try{stubs[k]()}catch(e){}
  const tag=el&&el.tagName;
  if(!el||denied.has(el)||!(tag==='SCRIPT'||tag==='LINK'||tag==='IMG'))return;
  denied.add(el);
  setTimeout(()=>{try{el.dispatchEvent(new Event(tag==='SCRIPT'?'load':'error'))}catch(e){}},0);
 };
 try{const f=window.fetch;window.fetch=mask(function(i){const u=typeof i==='string'?i:(i&&(i.url||i.href));if(u&&bad(u)){const k=kind(match(hostOf(u)));if(k)try{stubs[k]()}catch(e){}return Promise.reject(new TypeError('Failed to fetch'))}return f.apply(this,arguments)},f)}catch(e){}
 try{const o=XMLHttpRequest.prototype.open,s=XMLHttpRequest.prototype.send;
  XMLHttpRequest.prototype.open=mask(function(m,u){this.__b=bad(u);return o.apply(this,arguments)},o);
  XMLHttpRequest.prototype.send=mask(function(){if(this.__b){const x=this;setTimeout(()=>{try{x.dispatchEvent(new Event('error'));x.dispatchEvent(new Event('loadend'))}catch(e){}});return}return s.apply(this,arguments)},s)}catch(e){}
 // sendBeacon: сообщаем об «успешной постановке в очередь», иначе страницы пробуют запасной fetch.
 try{const b=navigator.sendBeacon;navigator.sendBeacon=mask(function(u){return bad(u)?true:b.apply(this,arguments)},b)}catch(e){}
 for(const [C,a] of[[HTMLScriptElement,'src'],[HTMLImageElement,'src'],[HTMLIFrameElement,'src'],[HTMLLinkElement,'href']]){
  try{const d=Object.getOwnPropertyDescriptor(C.prototype,a);if(d&&d.set){
   const set=mask(function(v){if(bad(v)){deny(this,v);return}d.set.call(this,v)},d.set);
   Object.defineProperty(C.prototype,a,{...d,set});
  }}catch(e){}
 }
 try{const sa=Element.prototype.setAttribute;Element.prototype.setAttribute=mask(function(n,v){
  if(/^(src|href)$/i.test(String(n))&&/^(SCRIPT|IMG|IFRAME|LINK)$/.test(this.tagName)&&bad(v)){deny(this,v);return}return sa.apply(this,arguments)},sa)}catch(e){}
 const hit=n=>n&&n.nodeType===1&&/^(SCRIPT|IMG|IFRAME)$/.test(n.tagName)&&n.src&&bad(n.src);
 try{for(const m of['appendChild','insertBefore']){const o=Node.prototype[m];Node.prototype[m]=mask(function(n){if(hit(n)){deny(n,n.src);return n}return o.apply(this,arguments)},o)}}catch(e){}
 try{for(const m of['append','prepend'])for(const P of[Element.prototype,DocumentFragment.prototype]){
  const o=P[m];if(!o)continue;
  P[m]=mask(function(){const a=[];for(const n of arguments){if(hit(n))deny(n,n.src);else a.push(n)}return o.apply(this,a)},o);
 }}catch(e){}
 try{const o=Element.prototype.insertAdjacentElement;Element.prototype.insertAdjacentElement=mask(function(p,n){if(hit(n)){deny(n,n.src);return n}return o.apply(this,arguments)},o)}catch(e){}
 try{new MutationObserver(ms=>{for(const m of ms)for(const n of m.addedNodes)if(hit(n)){const u=n.src;n.remove();deny(n,u)}}).observe(document,{childList:true,subtree:true})}catch(e){}
 // ---- косметические правила: прячем пустые рекламные блоки ----
 // Универсальные имена классов (.advertisement, .ad-slot…) скрываем только у блоков без настоящего
 // содержимого: иначе пропадают куски обычных страниц. Если браузер не знает :has(), правило просто отбрасывается.
 try{
  const css=new CSSStyleSheet();
  css.replaceSync(
   'ins.adsbygoogle,.adsbygoogle,amp-ad,[id^="google_ads_"],[id^="div-gpt-ad"],[data-google-query-id],ins[data-ad-slot],'+
   'iframe[src*="doubleclick.net"],iframe[src*="googlesyndication.com"],[id^="taboola-"],.OUTBRAIN,[id^="outbrain"]{display:none!important}'+
   ':is(.ad-banner,.ad-slot,.ad-container,.advertisement,#ad-banner,.sponsored-ad):not(:has(p,h1,h2,h3,h4,li,form,input,button,video,article,main,nav,table)){display:none!important}');
  // Страница может перезаписать adoptedStyleSheets целиком — возвращаем наш лист.
  const keep=()=>{try{if(!document.adoptedStyleSheets.includes(css))document.adoptedStyleSheets=[...document.adoptedStyleSheets,css]}catch(e){}};
  keep();addEventListener('DOMContentLoaded',keep,{once:true});addEventListener('load',keep,{once:true});
 }catch(e){}
})();
