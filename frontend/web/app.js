const $=id=>document.getElementById(id), paths={
plus:'M12 5v14M5 12h14',panel:'M5 4h14q2 0 2 2v12q0 2-2 2H5q-2 0-2-2V6q0-2 2-2M9 4v16',back:'M15 5l-7 7 7 7',forward:'M9 5l7 7-7 7',reload:'M20 10a8 8 0 1 0-2 8M20 4v6h-6',up:'M12 20V4m-7 7 7-7 7 7',x:'M6 6l12 12M6 18 18 6',star:'M12 2l3 7 7 .5-5.5 5 1.7 7L12 18l-6.2 3.5 1.7-7-5.5-5L9 9Z',chat:'M14 14a5.5 5.5 0 1 1-10 3l-1 3 3-1a5.5 5.5 0 0 1 8-5M9 9a6 6 0 1 1 11 4l1 3-3-1-3 1'}
function icon(name){return '<svg aria-hidden="true" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"><path d="'+paths[name]+'"/></svg>'}

Object.assign(paths,{
home:'M3 10l9-8 9 8v10h-6v-7H9v7H3Z',down:'m6 9 6 6 6-6',sliders:'M3 7h3m5 0h10M3 17h10m5 0h3M11 7a2.5 2.5 0 1 1-5 0 2.5 2.5 0 1 1 5 0M18 17a2.5 2.5 0 1 1-5 0 2.5 2.5 0 1 1 5 0',
copy:'M8 8h12v13H8zM4 16V3h11',bookmark:'M6 3h12v18l-6-4-6 4Z',more:'M12 5v.8M12 12v.8M12 19v.8',
clock:'M21 12a9 9 0 1 1-18 0 9 9 0 1 1 18 0M12 7v5l3 2',find:'M17 10a7 7 0 1 1-14 0 7 7 0 1 1 14 0m-2 5 6 6',shield:'M12 2l8 3v6q0 7-8 11-8-4-8-11V5zM8 11l3 3 5-5',theme:'M21 12a9 9 0 1 1-18 0 9 9 0 1 1 18 0M12 3v18M15 5v14M18 7v10',external:'M14 3h7v7M21 3 10 14M10 5H4v15h15v-6',pin:'M8 3h8l1 9 3 3H4l3-3ZM12 15v6',edit:'M4 16 17 3l4 4L8 20l-5 1zM14 6l4 4',check:'M4 13l5 5L20 6',globe:'M21 12a9 9 0 1 1-18 0 9 9 0 1 1 18 0M3 12h18M12 3q-9 9 0 18 9-9 0-18',about:'M21 12a9 9 0 1 1-18 0 9 9 0 1 1 18 0M12 11v6m0-10v.5'
})
document.querySelectorAll('[data-icon]').forEach(b=>b.innerHTML=icon(b.dataset.icon))
const desktop=window.meowDesktop
document.documentElement.classList.toggle('native-title',!!desktop?.windowsTitle)
const embedded=!!desktop||new URLSearchParams(location.search).get('app')==='1'
document.documentElement.classList.toggle('embedded',embedded)
const q=$('q'),a=$('addr'),page=$('page'),menu=$('menu'),tabs=[],closed=[]
const engines={Google:'https://www.google.com/search?q=',DuckDuckGo:'https://duckduckgo.com/?q=',Bing:'https://www.bing.com/search?q='}
const defaults={theme:'Светлая',engine:'Google',motion:true,tabMotion:true,links:false,keep:true,suggest:true,home:false,restore:false}
const initial=[['Google','https://google.com'],['YouTube','https://youtube.com'],['GitHub','https://github.com'],['Википедия','https://ru.wikipedia.org']].map(([name,url])=>({name,url}))
function read(k,f){try{return JSON.parse(localStorage.getItem('meow.'+k))??f}catch{return f}}
function save(k,v){try{localStorage.setItem('meow.'+k,JSON.stringify(v))}catch{notify('Сохранение недоступно')}}
let prefs={...defaults,...read('prefs',{})},marks=read('marks',[]),historyLog=read('history',[]),links=read('links',initial),t,timer,active,choice,options
const routes={newtab:['New Tab','plus'],settings:['Настройки','sliders'],'settings/appearance':['Внешний вид','theme'],'settings/search':['Поисковая система','find'],'settings/privacy':['Конфиденциальность','shield'],history:['История','clock'],bookmarks:['Закладки','bookmark'],about:['О Meow','about'],engine:['Meow Engine','globe'],js:['JavaScript Lab','sliders']}
const home='meow://newtab',current=()=>t.entries[t.pos],route=u=>u.slice(7),title=u=>routes[route(u)]?.[0]||host(u)||'Страница не найдена'
function enginePage(u){return !!host(u)||/^meow:\/\/(engine|js)(#.*)?$/.test(u)}
function host(u){try{return /^https?:/.test(u)?new URL(u).hostname.replace(/^www\./,''):''}catch{return ''}}
function parse(v,search=true){
 v=v.trim();if(!v)return ''
 if(/^meow:\/\//i.test(v))return v.toLowerCase().replace(/\/$/,'')
 try{if(/^(https?:\/\/|localhost[/:]?|[^\s/:]+\.[\p{L}\d-]{2,}([/:?#]|$))/iu.test(v)){let u=new URL(/^https?:/i.test(v)?v:'https://'+v);if(['https:','http:'].includes(u.protocol)&&!u.username&&!u.password)return u.href}}catch{}
 return search?engines[prefs.engine]+encodeURIComponent(v):''
}
function el(parent,tag,cls='',txt=''){let n=document.createElement(tag);n.className=cls;n.textContent=txt;parent.append(n);return n}
function button(p,name,ico,fn,cls=''){let b=el(p,'button',cls);if(ico)b.innerHTML=icon(ico);if(name)el(b,'span','',name);b.onclick=fn;return b}
function small(p,name,ico,fn){let b=button(p,'',ico,fn,'mini');b.title=name;return b}
function notify(s){clearTimeout(timer);$('toast').textContent=s;$('toast').hidden=false;timer=setTimeout(()=>$('toast').hidden=true,2200)}

function dismiss(){if(active)active.setAttribute('aria-expanded','false');active?.removeAttribute('aria-activedescendant');active=null;choice=-1;$('matches').hidden=true;$('list').replaceChildren();$('links').hidden=!prefs.links}
function hide(){dismiss();menu.hidden=true}
function popup(anchor,rows,left=false){
 let same=!menu.hidden&&menu.anchor===anchor;hide();if(same)return
 menu.anchor=anchor;menu.replaceChildren();menu.hidden=false
 rows.forEach(([name,i,fn])=>{if(!name)return el(menu,'hr');let b=button(menu,name,i,()=>{hide();fn()});b.disabled=!fn;if(name==='Размер окна')b.classList.add('window-only')})
 let r=anchor.getBoundingClientRect(),f=$('frame').getBoundingClientRect()
 menu.style.left=Math.max(5,Math.min(f.width-menu.offsetWidth-6,(left?r.left:r.right-menu.offsetWidth)-f.left))+'px'
 menu.style.top=Math.max(4,Math.min(f.height-menu.offsetHeight-5,r.bottom-f.top+6))+'px'
}
function persist(){save('session',prefs.restore?{tabs,index:tabs.indexOf(t)}:null)}
function fresh(u=home){return {entries:[u],pos:0,draft:'',pinned:false}}
function create(u=home,obj=fresh(u)){if(tabs.length>=512){notify('Достигнут предел вкладок');return}tabs.push(obj);if(obj.pinned)tabs.sort((a,b)=>Number(b.pinned)-Number(a.pinned));t=obj;draw();if(u===home&&innerWidth>760&&window===window.top)q.focus({preventScroll:true})}
function remove(x){let i=tabs.indexOf(x);if(i<0)return;closed.unshift(x);closed.splice(12);tabs.splice(i,1);if(!tabs.length)return create();if(x===t)t=tabs[Math.min(i,tabs.length-1)];draw()}
function reopen(){if(closed.length)create('',closed.shift())}
function switchTab(x){if(x===t)return;t=x;draw()}
function tabMenu(node,x){popup(node,[[x.pinned?'Открепить':'Закрепить','pin',()=>{x.pinned=!x.pinned;tabs.sort((a,b)=>Number(b.pinned)-Number(a.pinned));renderTabs();persist()}],['Дублировать','copy',()=>create(x.entries[x.pos])],['Закрыть вкладку','x',()=>remove(x)],['Вернуть закрытую','reload',closed.length?reopen:null]],true)}
const strip=$('tabs'),tabNodes=new Map()
const reduceMotion=matchMedia('(prefers-reduced-motion: reduce)')
let initialized=false,observedTab=null
const trackWidth=new ResizeObserver(revealTab)
function revealTab(){
 const active=strip.querySelector('.active:not(.closing)')
 if(!active||!strip.clientWidth)return
 const pad=8,left=active.offsetLeft-pad,right=active.offsetLeft+active.offsetWidth+pad
 if(left<strip.scrollLeft)strip.scrollLeft=left
 else if(right>strip.scrollLeft+strip.clientWidth)strip.scrollLeft=right-strip.clientWidth
}
function buildTab(x){
 const n=el(strip,'div','tab')
 const b=button(n,'','',()=>switchTab(x),'tab-title')
 small(n,'Закрыть вкладку','x',()=>remove(x)).className='remove'
 n.oncontextmenu=e=>{e.preventDefault();tabMenu(n,x)}
 n.onmousedown=e=>{if(e.button===1)e.preventDefault()}
 n.onauxclick=e=>{if(e.button===1)remove(x)}
 tabNodes.set(x,n)
 return n
}
function renderTabs(){
 const live=new Set(tabs),animate=initialized&&prefs.tabMotion&&!reduceMotion.matches
 const timing={duration:175,easing:'cubic-bezier(.2,.75,.25,1)'}
 for(const [x,n] of tabNodes){
  if(live.has(x))continue
  tabNodes.delete(x)
  if(!animate||!n.offsetWidth){n.remove();continue}
  const width=n.getBoundingClientRect().width
  n.getAnimations().forEach(a=>a.cancel())
  n.inert=true;n.classList.add('closing');n.classList.remove('active')
  n.style.flex='0 0 auto';n.style.width=width+'px'
  n.style.minWidth='0'
  const exit=n.animate([{width:width+'px',opacity:1},{width:'0px',opacity:0,marginRight:'-6px'}],timing)
  exit.onfinish=exit.oncancel=()=>{n.remove();revealTab()}
 }
 let previous=null
 for(const x of tabs){
  const fresh=!tabNodes.has(x),n=tabNodes.get(x)||buildTab(x),u=x.entries[x.pos],b=n.firstElementChild
  n.classList.toggle('active',x===t);n.classList.toggle('pinned',!!x.pinned)
  n.setAttribute('aria-current',x===t?'page':'false')
  const displayed=x.titleURL===u&&x.pageTitle?x.pageTitle:title(u)
  if(n.url!==u||n.pin!==x.pinned||n.displayed!==displayed){
   n.url=u;n.pin=x.pinned;n.displayed=displayed
   b.innerHTML=x.pinned?icon('pin'):u===home?'<img src="meow.png" draggable="false" alt="">':icon(routes[route(u)]?.[1]||'globe')
   el(b,'span','',displayed);b.title=displayed;b.setAttribute('aria-label',b.title)
  }
  let target=previous?previous.nextElementSibling:strip.firstElementChild
  while(target?.classList.contains('closing'))target=target.nextElementSibling
  if(target!==n)strip.insertBefore(n,target)
  previous=n
  if(fresh&&animate){
   const end=x.pinned?40:204
   const enter=n.animate([{width:'0px',minWidth:'0px',opacity:0,marginRight:'-6px'},
    {width:end+'px',minWidth:(x.pinned?40:60)+'px',opacity:1,marginRight:'0px'}],timing)
   enter.onfinish=revealTab
  }
 }
 const next=tabNodes.get(t)
 if(next!==observedTab){
  if(observedTab)trackWidth.unobserve(observedTab)
  trackWidth.observe(next);observedTab=next
 }
 initialized=true;revealTab()
}
trackWidth.observe(strip)
function openExternal(u){
 if(desktop)return
 if(embedded&&window.chrome?.webview){window.chrome.webview.postMessage({type:'open-url',url:u});return}
 window.open(u,'_blank','noopener,noreferrer')
}
function visit(v){
 const u=parse(v);if(!u)return
 if(host(u)){
 openExternal(u)
 if(prefs.keep){historyLog=[{url:u,name:parse(v,false)?title(u):v,time:Date.now()},...historyLog.filter(x=>x.url!==u)].slice(0,250);save('history',historyLog)}
 }
 if(u!==current()){t.entries.splice(++t.pos,Infinity,u)}
 t.draft='';draw()
}
function apply(){
 document.documentElement.classList.toggle('dark',prefs.theme==='Тёмная'||prefs.theme==='Системная'&&matchMedia('(prefers-color-scheme: dark)').matches)
 desktop?.caption?.(document.documentElement.classList.contains('dark'));document.documentElement.classList.toggle('still',!prefs.motion);$('home').hidden=!prefs.home;$('links').hidden=!prefs.links
 $('extra').title='Поиск · '+prefs.engine
}
function star(){let on=marks.some(x=>x.url===current());$('fav').classList.toggle('marked',on);$('fav').title=on?'Удалить закладку':'Добавить в закладки'}
function draw(){
 hide();apply();renderTabs();persist();let u=current(),r=route(u)
 a.value=u;q.value=t.draft;star();$('back').disabled=!t.pos;$('forward').disabled=t.pos===t.entries.length-1
 document.title=title(u)+' · Meow';$('start').hidden=u!==home;page.hidden=u===home;page.replaceChildren();page.scrollTop=0
 page.classList.toggle('remote',!!desktop&&enginePage(u))
 if(desktop){
   currentEpoch++;
   if(enginePage(u)){
    page.append(surface.node);surface.clear();
    if(!surface.gl){desktop.show(tabId(t),'',tabs.map(tabId),currentEpoch);el(page,'div','engine-loading','WebGL 2 недоступен. Проверьте графический драйвер.');return}
    measureSurface();
   }
   desktop.show(tabId(t),enginePage(u)?u:'',tabs.map(tabId),currentEpoch)
   if(enginePage(u)){el(page,'div','engine-loading','Загрузка…');return}
 }
 if(u===home){renderLinks();if(t.draft)suggest(q);return}
 if(r.startsWith('settings')&&routes[r])settings(r)
 else if(['history','bookmarks'].includes(r))collection(r)
 else{
 const box=el(page,'div','message');box.innerHTML=r==='about'?'<img src="meow.png" alt="Meow" height="84">':icon(host(u)?'external':'about')
 el(box,'h1','',title(u));el(box,'p','',host(u)?'Внешние сайты открываются в отдельной вкладке браузера.':r==='about'?'Meow · 0.11.0. Electron — оболочка; сайты обрабатывает собственный Meow Engine.':'Такой внутренней страницы нет.')
 if(host(u)){el(box,'code','',u);button(box,'Открыть ещё раз','external',()=>openExternal(u),'primary')}
 else if(r==='about'){let l=el(box,'a','primary','Руководство по стилю');l.href='guide.html';l.target='_blank'}
 button(box,'На главную','home',()=>visit(home))
 }

}
function filterField(parent){
 const wrap=el(parent,'div','filter-wrap')
 wrap.innerHTML=icon('find')
 return el(wrap,'input','filter')
}
function settings(r){
 let shell=el(page,'div','shell'),rail=el(shell,'div','rail'),body=el(shell,'div','body')
 el(rail,'h2','','Настройки')
 for(let key of ['settings','settings/appearance','settings/search','settings/privacy','about']){
 let [name,i]=routes[key];button(rail,key==='settings'?'Основные':name,i,()=>visit('meow://'+key),key===r?'chosen':'')
 }
 el(body,'h1','',r==='settings'?'Основные':routes[r][0])
 const filter=filterField(body);filter.placeholder='Найти настройку';filter.setAttribute('aria-label',filter.placeholder)
 let rows=[
 ['settings','restore','Восстанавливать вкладки','Открывать последнюю сессию при запуске'],
 ['settings/appearance','theme','Тема','Цвет окна и внутренних страниц',['Светлая','Тёмная','Системная']],
 ['settings/appearance','motion','Отклик кнопок','Плавная подсветка при наведении и нажатии'],
 ['settings/appearance','tabMotion','Анимация вкладок','Плавное открытие и закрытие'],
 ['settings/appearance','links','Быстрые ссылки','Показывать под строкой поиска'],
 ['settings/appearance','home','Кнопка «Домой»','Показывать на панели навигации'],
 ['settings/search','engine','Поисковая система','Для обеих строк ввода',Object.keys(engines)],
 ['settings/search','suggest','Подсказки','Использовать историю, закладки и варианты запроса'],
 ['settings/privacy','keep','Сохранять историю','До 250 последних переходов на этом устройстве'],
 ['settings/privacy','clear','Очистить историю','Закладки и открытые вкладки сохранятся'],
 ['settings','reset','Сбросить настройки','Закладки и быстрые ссылки сохранятся']]
 let group=el(body,'div','group')
 function show(){
 group.replaceChildren()
 for(let [key,k,name,desc,values] of rows){
 if(filter.value?!((name+' '+desc).toLowerCase().includes(filter.value.toLowerCase())):key!==r)continue
 let row=el(group,'div','setting'),txt=el(row,'div');el(txt,'strong','',name);el(txt,'small','',desc)
 let control
 if(values){control=el(row,'select');for(let v of values)el(control,'option','',v);control.value=prefs[k];control.onchange=()=>change(control.value)}
 else if(k in prefs){control=button(row,'','',()=>change(!prefs[k]),'switch');control.setAttribute('role','switch');control.setAttribute('aria-checked',prefs[k])}
 else{control=button(row,k==='clear'?'Очистить':'Сбросить','',()=>{if(k==='clear')clearLog();else{prefs={...defaults};save('prefs',prefs);draw();notify('Настройки сброшены')}},'soft')}
 control.setAttribute('aria-label',name)
 function change(value){prefs[k]=value;save('prefs',prefs);apply();persist();if(!values)control.setAttribute('aria-checked',value)}
 }
 if(!group.children.length)el(group,'p','empty','Ничего не найдено')
 }
 filter.oninput=show;show()
 if(r==='settings'){for(let k of ['bookmarks','history'])button(body,routes[k][0],routes[k][1],()=>visit('meow://'+k),'jump')}
 if(r==='settings/privacy')el(body,'p','note','Очистка журнала Meow не удаляет историю внешнего браузера. При включённом восстановлении сессии адреса вкладок и черновики сохраняются отдельно.')
}
function clearLog(){historyLog=[];save('history',[]);notify('История Meow очищена')}
function collection(r){
 let saved=r==='bookmarks',body=el(page,'div','body collection'),top=el(body,'div','top')
 el(top,'h1','',routes[r][0]);button(top,saved?'Добавить':'Очистить',saved?'plus':'x',()=>{if(saved)edit(marks);else{clearLog();show()}},'soft')
 let f=filterField(body);f.placeholder=saved?'Поиск по закладкам':'Поиск в истории';f.setAttribute('aria-label',f.placeholder)
 let group=el(body,'div','group')
 function show(){
 group.replaceChildren();let data=saved?marks:historyLog
 for(let x of data.filter(x=>(x.name+' '+x.url).toLowerCase().includes(f.value.toLowerCase()))){
 let line=el(group,'div','setting'),b=button(line,x.name,saved?'bookmark':'clock',()=>visit(x.url),'entry')
 el(b.lastChild,'small','',(saved?'':new Date(x.time).toLocaleString('ru')+' · ')+x.url)
 if(saved)small(line,'Изменить','edit',()=>edit(data,x))
 small(line,'Удалить','x',()=>{data.splice(data.indexOf(x),1);save(saved?'marks':'history',data);star();show()})
 }
 if(!group.children.length)el(group,'p','empty',f.value?'Совпадений нет':saved?'Здесь появятся страницы, отмеченные звёздочкой.':'История пока пуста')
 }
 f.oninput=show;show()
}
function edit(data,x){
 hide();$('heading').textContent=(x?'Изменить':'Добавить')+(data===links?' ссылку':' закладку');$('label').value=x?.name||'';$('url').value=x?.url||'';$('error').textContent='';$('modal').showModal()
 $('edit').onsubmit=e=>{e.preventDefault();let u=parse($('url').value,false),name=$('label').value.trim()
 if(!name||!u||u.startsWith('meow:')&&!routes[route(u)])return $('error').textContent='Укажите название и корректный адрес'
 if(data.some(i=>i!==x&&parse(i.url,false)===u))return $('error').textContent='Такой адрес уже есть'
 if(x)Object.assign(x,{url:u,name});else data.push({url:u,name});save(data===links?'links':'marks',data);$('modal').close();draw()}
}
$('cancel').onclick=()=>$('modal').close()
function renderLinks(){
 let box=$('links');box.replaceChildren()
 const brands={'google.com':'<b class="google">G</b>','youtube.com':'<b class="youtube">▶</b>','github.com':'<svg viewBox="0 0 24 24" fill="currentColor"><path d="M12 1a11 11 0 0 0-3.5 21.4c.55.1.75-.24.75-.53v-2.1c-3.06.67-3.7-1.3-3.7-1.3-.5-1.26-1.22-1.6-1.22-1.6-1-.68.08-.67.08-.67 1.1.08 1.68 1.14 1.68 1.14.98 1.68 2.57 1.2 3.2.92.1-.71.38-1.2.7-1.47-2.45-.28-5.02-1.22-5.02-5.44 0-1.2.43-2.18 1.14-2.95-.12-.28-.5-1.4.11-2.91 0 0 .93-.3 3.03 1.13a10.6 10.6 0 0 1 5.5 0c2.1-1.43 3.02-1.13 3.02-1.13.61 1.51.23 2.63.12 2.91.71.77 1.14 1.75 1.14 2.95 0 4.23-2.58 5.16-5.03 5.43.4.34.75 1 .75 2.04v3.05c0 .3.2.64.76.53A11 11 0 0 0 12 1"/></svg>','ru.wikipedia.org':'<b class="wiki">W</b>'}
 for(let x of links){
 let wrap=el(box,'div','quick'),b=button(wrap,'','',()=>visit(x.url));let circle=el(b,'div','circle');circle.innerHTML=brands[host(x.url)]||icon('globe');el(b,'span','',x.name);b.title=x.url
 function manage(e){e.preventDefault();popup(wrap,[['Изменить','edit',()=>edit(links,x)],['Удалить','x',()=>{links.splice(links.indexOf(x),1);save('links',links);renderLinks()}]])}
 small(wrap,'Управление ссылкой','more',manage);wrap.oncontextmenu=manage
 }
 if(links.length<8){let b=button(el(box,'div','quick'),'','',()=>edit(links));el(b,'div','circle').innerHTML=icon('plus');el(b,'span','','Добавить')}
}
function choose(i){choice=i;options.forEach((x,j)=>x.node.setAttribute('aria-selected',j===i));active.setAttribute('aria-activedescendant',options[i].node.id);let n=options[i].node,p=n.parentElement;if(n.offsetTop<p.scrollTop)p.scrollTop=n.offsetTop;else if(n.offsetTop+n.offsetHeight>p.scrollTop+p.clientHeight)p.scrollTop=n.offsetTop+n.offsetHeight-p.clientHeight}
function suggest(input,all=false){
 let top=input===a,v=all?'':input.value.trim(),key=v.toLowerCase(),list=top?$('matches'):$('list'),fresh=active!==input
 if(!top)t.draft=input.value
 if(!v&&!top||!prefs.suggest&&!key.startsWith('meow:'))return dismiss()
 if(fresh)hide();active=input;options=[];list.replaceChildren()
 function add(name,url,i,desc=''){if(!options.some(o=>o.url===url)&&options.length<(top?9:5))options.push({name,url,i,desc})}
 if(v&&!key.startsWith('meow:'))add(v,v,parse(v,false)?'globe':top?'find':'chat',top?(parse(v,false)?'Перейти':prefs.engine):'')
 if(top||key.startsWith('meow:'))for(let r in routes){let [n,i]=routes[r],u='meow://'+r;if((u+' '+n).toLowerCase().includes(key))add(n,u,i,u)}
 if(key.startsWith('meow:')&&!options.length)add(v,v,'about','Неизвестная страница');if(prefs.suggest)for(let x of [...marks,...historyLog])if((x.name+' '+x.url).toLowerCase().includes(key))add(x.name,x.url,'clock',x.url)
 if(v&&!parse(v,false))for(let s of (key==='vrbo'?[' login',' owner login',' south padre island texas',' port aransas texas']:[' официальный сайт',' отзывы',' на карте',' новости']))add(v+s,v+s,'chat')
 if(!options.length)return dismiss()
 list.hidden=false;input.setAttribute('aria-expanded','true');if(!top)$('links').hidden=true
 options.forEach((o,i)=>{let b=o.node=button(list,o.name,o.i,()=>visit(o.url),'row');if(o.desc)el(b,'small','',o.desc);b.id='opt'+i;b.tabIndex=-1;b.setAttribute('role','option');b.onpointermove=e=>{if(e.pointerType!=='touch'&&choice!==i)choose(i)};b.onpointerdown=e=>e.preventDefault()})
 choose(0)
}
for(let input of [q,a]){
 input.oninput=()=>suggest(input);input.onkeydown=e=>{
 if(e.isComposing)return
 if(e.key==='Enter'){e.preventDefault();let v=active===input&&choice>=0?options[choice].url:input.value;if(!v.trim())return;input.blur();visit(v)}
 if(['ArrowUp','ArrowDown'].includes(e.key)){e.preventDefault();if(active!==input)suggest(input);else if(choice<0)choose(e.key==='ArrowDown'?0:options.length-1);else choose((choice+(e.key==='ArrowDown'?1:-1)+options.length)%options.length)}
 }
}
q.onclick=()=>suggest(q);a.onfocus=()=>{a.select();suggest(a,true);choice=-1;options?.forEach(x=>x.node.setAttribute('aria-selected','false'));a.removeAttribute('aria-activedescendant')}
a.onblur=()=>{a.value=current()}
$('search').onsubmit=e=>{e.preventDefault();visit(active===q?options[choice].url:q.value)}
$('extra').onclick=()=>popup($('extra'),Object.keys(engines).map(e=>[e,e===prefs.engine?'check':'find',()=>{prefs.engine=e;save('prefs',prefs);apply();q.focus();notify('Поиск · '+e)}]),true)
$('add').onclick=()=>create();$('red').onclick=()=>{hide();tabs.length=0;create();$('yellow').click()}
$('green').onclick=()=>{$('green').title=$('frame').classList.toggle('full')?'Восстановить размер':'Развернуть окно'}
$('yellow').onclick=()=>{$('frame').hidden=true;$('restore').hidden=false}
$('restore').onclick=()=>{$('frame').hidden=false;$('restore').hidden=true}
$('home').onclick=()=>visit(home);$('book').onclick=()=>visit('meow://bookmarks')
$('side').onclick=()=>popup($('side'),['bookmarks','history','settings'].map(k=>[...routes[k],()=>visit('meow://'+k)]),true)
$('back').onclick=()=>{t.pos--;draw()};$('forward').onclick=()=>{t.pos++;draw()}
$('reload').onclick=()=>{if(desktop&&enginePage(current()))desktop.reload();else if(host(current()))openExternal(current());else draw()}
$('fav').onclick=()=>{let url=current(),i=marks.findIndex(m=>m.url===url);if(i<0)marks.unshift({name:title(url),url});else marks.splice(i,1);save('marks',marks);star();notify(i<0?'Закладка добавлена':'Закладка удалена');if(url==='meow://bookmarks')draw()}
$('copy').onclick=async()=>{try{await navigator.clipboard.writeText(current());notify('Адрес скопирован')}catch{a.focus();a.select();notify('Нажмите Ctrl+C')}}
$('info').onclick=()=>notify(host(current())?'Внешняя страница · '+host(current()):'Внутренняя страница Meow')
$('tablist').onclick=()=>popup($('tablist'),tabs.map(x=>[title(x.entries[x.pos]),x===t?'check':'panel',()=>switchTab(x)]).concat([[],['Вернуть закрытую','reload',closed.length?reopen:null]]))
$('profile').onclick=()=>popup($('profile'),[['Новая вкладка','plus',()=>create()],['Вернуть закрытую','reload',closed.length?reopen:null],[],...['history','bookmarks','settings','engine','js','about'].map(k=>[...routes[k],()=>visit('meow://'+k)]),[],['Пример vrbo','find',()=>{create();q.value='vrbo';suggest(q)}],['Размер окна','panel',()=>$('green').click()]])
document.onpointerdown=e=>{if(!menu.hidden&&menu.anchor?.contains(e.target))return;if(!e.target.closest('#menu,#matches,#box,#addr')&&!menu.anchor?.contains(e.target))hide();if(e.target===q||e.target===a)menu.hidden=true}
$('tabs').addEventListener('wheel',e=>{
 const bar=e.currentTarget
 if(bar.scrollWidth>bar.clientWidth&&Math.abs(e.deltaY)>Math.abs(e.deltaX)){e.preventDefault();bar.scrollLeft+=e.deltaY}
},{passive:false})
window.addEventListener('resize',()=>{menu.hidden=true})
window.addEventListener('pagehide',persist);document.onkeydown=e=>{if($('modal').open)return;if(e.key==='Escape'){hide();if(document.activeElement===a)a.blur()}if(e.altKey&&e.key.toLowerCase()==='d'){e.preventDefault();a.focus();a.select()}if(e.altKey&&e.key.toLowerCase()==='n'){e.preventDefault();create()}}
document.onfocusin=e=>{if(active&&e.target!==active&&!e.target.closest('#box,#matches'))dismiss()}
matchMedia('(prefers-color-scheme: dark)').onchange=apply
// Desktop host: native pages stay outside the trusted HTML renderer.
const identities=new WeakMap()
let serial=0
function tabId(obj){if(!identities.has(obj))identities.set(obj,++serial);return identities.get(obj)}
let currentEpoch=0
const surface=desktop?new MeowSurface():null
function measureSurface(){
 if(!desktop||!surface?.node.isConnected)return
 const rect=surface.node.getBoundingClientRect()
 if(rect.width&&rect.height)desktop.viewport(rect.width,rect.height)
}
if(desktop){
 new ResizeObserver(measureSurface).observe(page)
 const node=surface.node
 let movement=null,scheduled=false
 function event(e,kind,extra={}){
  const r=node.getBoundingClientRect(),x=(e.clientX-r.left)*node.width/Math.max(1,r.width),y=(e.clientY-r.top)*node.height/Math.max(1,r.height)
  return {epoch:currentEpoch,kind,x,y,ctrl:e.ctrlKey,shift:e.shiftKey,alt:e.altKey,...extra}
 }
 node.addEventListener('pointermove',e=>{
  movement=event(e,'move')
  if(!scheduled){scheduled=true;requestAnimationFrame(()=>{scheduled=false;if(movement){desktop.input(movement);movement=null}})}
 })
 node.addEventListener('pointerdown',e=>{node.focus();node.setPointerCapture(e.pointerId);desktop.input(event(e,'button',{button:e.button,down:true}))})
 node.addEventListener('pointerup',e=>desktop.input(event(e,'button',{button:e.button,down:false})))
 node.addEventListener('pointercancel',e=>desktop.input(event(e,'button',{button:e.button,down:false})))
 node.addEventListener('pointerleave',e=>desktop.input(event(e,'leave')))
 node.addEventListener('contextmenu',e=>e.preventDefault())
 node.addEventListener('wheel',e=>{e.preventDefault();const scale=e.deltaMode===1?32:e.deltaMode===2?node.height:1;desktop.input(event(e,'wheel',{x:-e.deltaX*scale,y:-e.deltaY*scale}))},{passive:false})
 node.addEventListener('keydown',e=>{
  if(e.isComposing)return
  if(e.key.length===1&&!e.ctrlKey&&!e.altKey&&!e.metaKey){e.preventDefault();desktop.input(event(e,'text',{text:e.key}));return}
  if(e.ctrlKey&&e.key.toLowerCase()==='v'){e.preventDefault();navigator.clipboard.readText().then(text=>desktop.input(event(e,'text',{text:text.slice(0,1024)}))).catch(()=>{});return}
  e.preventDefault();desktop.input(event(e,'key',{key:e.key,down:true}))
 })
 node.addEventListener('keyup',e=>desktop.input(event(e,'key',{key:e.key,down:false})))
 desktop.listen(msg=>{
  if(msg.type==='engine_reset'){surface.reset();return}
  if(msg.type==='ready')return
  if(msg.type==='frame'){
   const visible=msg.epoch===currentEpoch&&msg.id===tabId(t)&&enginePage(current())
   try{surface.frame(msg,visible)}catch{if(visible)notify('Ошибка графического кадра Meow');return}
   if(visible){
    if(typeof msg.title==='string'&&msg.title&&msg.url===current()&&(t.titleURL!==msg.url||t.pageTitle!==msg.title.slice(0,256))){t.titleURL=msg.url;t.pageTitle=msg.title.slice(0,256);renderTabs();document.title=t.pageTitle+' · Meow'}
    page.querySelector('.engine-loading')?.remove()
    if(!surface.node.isConnected)page.replaceChildren(surface.node)
   }
   return
  }
  if(msg.type==='command'){
   if(msg.value==='address'){a.focus();a.select()}
   if(msg.value==='new')create()
   if(msg.value==='close')remove(t)
   if(msg.value==='reload')$('reload').click()
   if(msg.value==='back')$('back').click()
   if(msg.value==='forward')$('forward').click()
   if(msg.value==='reopen')reopen()
   if(msg.value==='next'||msg.value==='previous')switchTab(tabs[(tabs.indexOf(t)+(msg.value==='next'?1:-1)+tabs.length)%tabs.length])
   return
  }
  const x=tabs.find(o=>tabId(o)===msg.id)
  if(!x||!enginePage(x.entries[x.pos])||msg.epoch!==currentEpoch)return
  if(msg.type==='navigate'&&enginePage(msg.url)&&x===t){if(msg.newTab)create(msg.url);else visit(msg.url);return}
  if(msg.type==='popup'&&host(msg.url)){create(msg.url);return}
  if(msg.type==='failed'&&x===t){
   page.replaceChildren()
   const box=el(page,'div','message');el(box,'h1','','Не удалось открыть страницу')
   el(box,'p','',msg.reason);button(box,'Повторить','reload',()=>desktop.reload(),'primary')
   return
  }
  if(msg.type==='address'&&enginePage(msg.url)&&msg.url!==x.entries[x.pos]){
   if(msg.replace)x.entries[x.pos]=msg.url
   else x.entries.splice(++x.pos,Infinity,msg.url)
   persist();renderTabs()
   if(x===t){
    if(document.activeElement!==a)a.value=msg.url
    document.title=title(msg.url)+' · Meow';star();$('back').disabled=!t.pos;$('forward').disabled=t.pos===t.entries.length-1
   }
  }
 })
}
const session=prefs.restore&&read('session',null)
if(session?.tabs?.length){tabs.push(...session.tabs);t=tabs[session.index]||tabs[0];draw()}else create(home,{...fresh(),draft:embedded?'':'vrbo'})
