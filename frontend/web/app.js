let engineMediaDialog=null,engineMediaStream=null
const $=id=>document.getElementById(id), paths={
plus:'M12 5v14M5 12h14',panel:'M5 4h14q2 0 2 2v12q0 2-2 2H5q-2 0-2-2V6q0-2 2-2M9 4v16',back:'M15 5l-7 7 7 7',forward:'M9 5l7 7-7 7',reload:'M20 10a8 8 0 1 0-2 8M20 4v6h-6',up:'M12 20V4m-7 7 7-7 7 7',x:'M6 6l12 12M6 18 18 6',star:'M12 2l3 7 7 .5-5.5 5 1.7 7L12 18l-6.2 3.5 1.7-7-5.5-5L9 9Z',chat:'M14 14a5.5 5.5 0 1 1-10 3l-1 3 3-1a5.5 5.5 0 0 1 8-5M9 9a6 6 0 1 1 11 4l1 3-3-1-3 1'}
function icon(name){if(name==='more')return '<svg aria-hidden="true" viewBox="0 0 24 24" fill="currentColor"><circle cx="12" cy="5" r="1.8"/><circle cx="12" cy="12" r="1.8"/><circle cx="12" cy="19" r="1.8"/></svg>';return '<svg aria-hidden="true" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"><path d="'+paths[name]+'"/></svg>'}
const nativeSend=message=>{if(!preview)window.ipc?.postMessage(JSON.stringify(message))}

Object.assign(paths,{
home:'M3 10l9-8 9 8v10h-6v-7H9v7H3Z',down:'m6 9 6 6 6-6',sliders:'M3 7h3m5 0h10M3 17h10m5 0h3M11 7a2.5 2.5 0 1 1-5 0 2.5 2.5 0 1 1 5 0M18 17a2.5 2.5 0 1 1-5 0 2.5 2.5 0 1 1 5 0',
copy:'M8 8h12v13H8zM4 16V3h11',bookmark:'M6 3h12v18l-6-4-6 4Z',
clock:'M21 12a9 9 0 1 1-18 0 9 9 0 1 1 18 0M12 7v5l3 2',find:'M17 10a7 7 0 1 1-14 0 7 7 0 1 1 14 0m-2 5 6 6',shield:'M12 2l8 3v6q0 7-8 11-8-4-8-11V5zM8 11l3 3 5-5',theme:'M21 12a9 9 0 1 1-18 0 9 9 0 1 1 18 0M12 3v18M15 5v14M18 7v10',external:'M14 3h7v7M21 3 10 14M10 5H4v15h15v-6',pin:'M8 3h8l1 9 3 3H4l3-3ZM12 15v6',edit:'M4 16 17 3l4 4L8 20l-5 1zM14 6l4 4',check:'M4 13l5 5L20 6',globe:'M21 12a9 9 0 1 1-18 0 9 9 0 1 1 18 0M3 12h18M12 3q-9 9 0 18 9-9 0-18',about:'M21 12a9 9 0 1 1-18 0 9 9 0 1 1 18 0M12 11v6m0-10v.5'
})
document.querySelectorAll('[data-icon]').forEach(b=>b.innerHTML=icon(b.dataset.icon))
const preview=new URLSearchParams(location.search).has('preview')
const desktop=preview?null:window.meowDesktop
document.documentElement.classList.toggle('native-title',!!desktop?.windowsTitle)
const embedded=!!desktop||new URLSearchParams(location.search).get('app')==='1'
document.documentElement.classList.toggle('embedded',embedded)
const q=$('q'),a=$('addr'),page=$('page'),menu=$('menu'),pageContextMenu=$('page-context-menu'),tabs=[],closed=[]
const engines={Google:'https://www.google.com/search?q=',DuckDuckGo:'https://duckduckgo.com/?q=',Bing:'https://www.bing.com/search?q='}
const translations={
 en:{
  'Сохранение недоступно':'Could not save settings','Новая вкладка':'New tab','Список вкладок':'Tab list','Меню Meow':'Meow menu','Свернуть окно':'Minimize','Развернуть окно':'Maximize','Закрыть окно':'Close window','Восстановить размер':'Restore window','История и закладки':'History and bookmarks',  'Назад':'Back','Вперёд':'Forward','Обновить':'Reload','Домой':'Home','О странице':'Page information','Адресная строка':'Address bar','Поиск или адрес':'Search or enter address','Копировать адрес':'Copy address','В закладки':'Bookmark this page','Закладки':'Bookmarks','Введите запрос или адрес':'Search the web or enter an address','Выбрать поиск':'Choose search engine','Открыть':'Open','Название':'Name','Адрес':'Address','Отмена':'Cancel','Сохранить':'Save','Настройки':'Settings','Внешний вид':'Appearance','Поисковая система':'Search engine','Конфиденциальность':'Privacy','История':'History','О Meow':'About Meow','Страница не найдена':'Page not found','Основные':'General','Найти настройку':'Search settings','Восстанавливать вкладки':'Restore tabs','Открывать последнюю сессию при запуске':'Restore the previous session on startup','Тема':'Theme','Цвет окна и внутренних страниц':'Window and internal page colors','Обычная':'Normal','Светлая':'Normal','Тёмная':'Dark','Зимняя':'Winter','Летняя':'Summer','Фурри':'Furry','Питомец':'Pet','Показывать питомца поверх страниц и перемещать его по окну браузера':'Show the pet above pages and move it around the browser window','Цветовая палитра и сезонные детали оформления':'Color palette and seasonal accents','Отклик кнопок':'Button response','Плавная подсветка при наведении и нажатии':'Smooth hover and press feedback','Анимация вкладок':'Tab animations','Плавное открытие и закрытие':'Animate tab opening and closing','Быстрые ссылки':'Quick links','Показывать под строкой поиска':'Show below the search box','Кнопка «Домой»':'Home button','Показывать на панели навигации':'Show on the navigation bar','Для обеих строк ввода':'For both search fields','Подсказки':'Suggestions','Использовать историю, закладки и варианты запроса':'Use history, bookmarks, and search suggestions','Сохранять историю':'Save browsing history','До 250 последних переходов на этом устройстве':'Keep up to 250 recent pages on this device','Очистить историю':'Clear history','Закладки и открытые вкладки сохранятся':'Bookmarks and open tabs will be kept','Сбросить настройки':'Reset settings','Сбросить':'Reset','Очистить':'Clear','Ничего не найдено':'No settings found','Очистка журнала Meow не удаляет историю внешнего браузера. При включённом восстановлении сессии адреса вкладок и черновики сохраняются отдельно.':'Clearing Meow history does not remove history from external browsers. When session restore is enabled, tab addresses and drafts are stored separately.','История Meow очищена':'Meow history cleared','Добавить':'Add','Поиск по закладкам':'Search bookmarks','Поиск в истории':'Search history','Изменить':'Edit','Удалить':'Remove','Совпадений нет':'No matches','Здесь появятся страницы, отмеченные звёздочкой.':'Pages you bookmark will appear here.','История пока пуста':'Your history is empty','Укажите название и корректный адрес':'Enter a name and a valid address','Такой адрес уже есть':'This address is already saved','Управление ссылкой':'Manage shortcut','Перейти':'Go to page','Неизвестная страница':'Unknown internal page','Официальный сайт':'Official website','отзывы':'reviews','на карте':'on the map','новости':'news','Достигнут предел вкладок':'Maximum number of tabs reached','Открепить':'Unpin tab','Закрепить':'Pin tab','Дублировать':'Duplicate tab','Закрыть вкладку':'Close tab','Вернуть закрытую':'Reopen closed tab','Поиск ·':'Search ·','Поиск':'Search','Закладка добавлена':'Bookmark added','Закладка удалена':'Bookmark removed','Нажмите Ctrl+C':'Press Ctrl+C','Внешняя страница ·':'External page ·','Внутренняя страница Meow':'Internal Meow page','Пример vrbo':'Try a sample search','Размер окна':'Window size','На главную':'Go to new tab','Внешние сайты открываются в отдельной вкладке браузера.':'External websites are displayed in the page area.','Meow · браузер на Rust и системном WebView.':'Meow · a browser built with Rust and WebView.','Такой внутренней страницы нет.':'This internal page does not exist.','Открыть ещё раз':'Open again','Руководство по стилю':'Engine guide','Не удалось открыть страницу':'Could not open page','Повторить':'Try again','Сохранение недоступно':'Could not save changes','Добавить ссылку':'Add shortcut','Добавить закладку':'Add bookmark','Внутренняя страница':'Internal page','Медленный экспериментальный движок':'Experimental engine; some sites may render incorrectly','WebView движок':'WebView engine','Экспериментальный CatEngine':'Experimental CatEngine','Язык':'Language','Английский':'English','Русский':'Russian','Движок страниц':'Page renderer','Выберите, чем отображать сайты и страницы движка':'Choose how websites and engine pages are rendered','Сайт отображается в области страницы Meow.':'The website is rendered in the Meow page area.','На главную страницу':'Open new tab','Лаборатория JavaScript':'JavaScript Lab','Внутренние страницы Meow':'Meow internal page','Копировать выделенное':'Copy selection','Найти выделенный текст':'Find selection','Открыть ссылку в новой вкладке':'Open link in new tab','Копировать адрес ссылки':'Copy link address','Открыть изображение в новой вкладке':'Open image in new tab','Копировать адрес изображения':'Copy image address','Выбрать всё':'Select all','Меню страницы':'Page context menu'
 },
 ru:{
  'New Tab':'Новая вкладка','JavaScript Lab':'Лаборатория JavaScript','Meow · New Tab':'Meow · Новая вкладка','Light':'Светлая','Dark':'Тёмная','System':'Системная','English':'Английский','Russian':'Русский','WebView engine':'WebView движок','Experimental CatEngine':'Экспериментальный CatEngine','Page renderer':'Движок страниц','Choose how websites and engine pages are rendered':'Выберите, чем отображать сайты и страницы движка','Internal page':'Внутренняя страница','Engine guide':'Руководство по движку'
 }
}
Object.assign(translations.en,{
 'Локальная страница Meow':'Meow browser page',
 'Язык интерфейса браузера':'Browser display language',
 'Экспериментальный движок может отображать сайты неполно':'The experimental renderer may not fully display some websites',
 'Медленный экспериментальный движок':'Experimental renderer; websites may not display correctly',
 'Эта страница отображается экспериментальным CatEngine. Выберите CatEngine в настройках движка страниц, чтобы открыть её.':'This page is rendered by experimental CatEngine. Select CatEngine in Page renderer settings to open it.',
 'Открыть настройки движка':'Open renderer settings',
 'Адрес скопирован':'Address copied',
 'Скопировано':'Copied',
 'Википедия':'Wikipedia',
 'CatEngine page':'CatEngine page',
 'WebGL 2 is unavailable. CatEngine cannot display this page.':'WebGL 2 is unavailable. CatEngine cannot display this page.',
 'ссылку':'shortcut',
 'закладку':'bookmark',
 'CatEngine':'CatEngine',
 'Meow Engine':'Meow Engine'
})
Object.assign(translations.ru,{
 'CatEngine page':'Страница CatEngine',
 'WebGL 2 is unavailable. CatEngine cannot display this page.':'WebGL 2 недоступен. CatEngine не может отобразить эту страницу.',
 'Could not open page':'Не удалось открыть страницу',
 'Try again':'Повторить',
 'Meow Engine':'Движок Meow',
 'Browser display language':'Язык интерфейса браузера',
 'The experimental renderer may not fully display some websites':'Экспериментальный движок может отображать сайты неполно'
})
Object.assign(translations.en,{
 'Фурри':'Furry','Готово':'Done','Не удалось скачать':'Download failed','Цвет фурри':'Furry color','Цвет маскота и питомца в теме «Фурри»':'Color of the mascot and pet in the Furry theme','Белый':'White','Закрыть остальные':'Close other tabs','Закрыто вкладок':'Tabs closed','Закрыть вкладки справа':'Close tabs to the right','Размер питомца':'Pet size','Насколько крупно показывать питомца':'How large the pet is shown','Маленький':'Small','Обычный':'Medium','Большой':'Large','Синий':'Blue','Зелёный':'Green','Красный':'Red','Жёлтый':'Yellow','Питомец':'Pet','Показывать питомца поверх страниц и перемещать его по окну браузера':'Show the pet above pages and move it around the browser window','Загрузки':'Downloads','Идёт скачивание':'Download in progress',
 'Коты':'Cats','Выберите кота в браузере':'Choose the cat shown in the browser','Рыжий':'Orange','Чёрный':'Black',
 'Руководство по стилю':'Style guide',
 'Быстрые действия':'Quick actions',
 'Библиотека':'Library',
 'К продукту':'Back to Meow',
 'Удалить запись?':'Remove this entry?','Запись будет удалена.':'This entry will be removed.','Удалить закладку':'Remove bookmark','Очистить историю?':'Clear history?','Сбросить настройки?':'Reset settings?',
 'Настройки сброшены':'Settings reset','Закладки и открытые вкладки сохранятся.':'Bookmarks and open tabs will be kept.',
 'Закладки и быстрые ссылки сохранятся.':'Bookmarks and shortcuts will be kept.'
})
Object.assign(translations.ru,{
 'Back to Meow':'К продукту'
})
Object.assign(translations.en,{
 'Проверить обновления':'Check for updates',
 'Обновление Meow Browser':'Meow Browser update',
 'Найдено обновление':'An update is available',
 'Заметки к выпуску':'Release notes',
 'Скачать и установить':'Download and install',
 'Позже':'Later',
 'Проверка обновлений…':'Checking for updates…',
 'Загрузка обновления…':'Downloading update…',
 'Проверка загруженного файла…':'Verifying downloaded file…',
 'Установка обновления. Meow Browser перезапустится.':'Installing update. Meow Browser will restart.',
 'Обновлений нет. У вас последняя версия.':'Meow Browser is up to date.',
 'Загрузка обновления отменена.':'Update download canceled.',
 'Проверить ещё раз':'Check again',
 'Автообновление сейчас доступно только в Windows.':'In-app updates are currently available on Windows only.',
 'Браузер обновлён':'Meow Browser has been updated',
 'Доступно обновление':'Update available',
 'Что нового':'What’s new',
 'Обновления':'Updates',
 'Проверяйте наличие новых версий браузера.':'Check for new browser versions.',
 'Meow стал ещё лучше':'Meow keeps getting better',
 'Вы используете последнюю установленную версию.':'You’re running the latest installed version.',
 'Загружаем новинки выпуска…':'Loading release highlights…',
 'Описание этого выпуска пока недоступно.':'Release highlights are currently unavailable.',
 'Начать работу':'Start browsing',
 'Не удалось обновить браузер. Предыдущая версия восстановлена.':'The update failed. The previous version was restored.'
})
Object.assign(translations.ru,{
 'Check for updates':'Проверить обновления',
 'Meow Browser update':'Обновление Meow Browser',
 'An update is available':'Найдено обновление',
 'Release notes':'Заметки к выпуску',
 'Download and install':'Скачать и установить',
 'Later':'Позже',
 'Checking for updates…':'Проверка обновлений…',
 'Downloading update…':'Загрузка обновления…',
 'Verifying downloaded file…':'Проверка загруженного файла…',
 'Installing update. Meow Browser will restart.':'Установка обновления. Meow Browser перезапустится.',
 'Meow Browser is up to date.':'Обновлений нет. У вас последняя версия.',
 'Update download canceled.':'Загрузка обновления отменена.',
 'Check again':'Проверить ещё раз',
 'In-app updates are currently available on Windows only.':'Автообновление сейчас доступно только в Windows.',
 'Meow Browser has been updated':'Браузер обновлён',
 'The update failed. The previous version was restored.':'Не удалось обновить браузер. Предыдущая версия восстановлена.'
})
const defaults={theme:'Обычная',engine:'Google',lang:'en',renderer:'webview',videoCompatibility:true,cat:'orange',motion:true,tabMotion:true,links:false,keep:true,suggest:true,home:false,restore:true,pet:false,furryColor:'white',petSize:'medium',petPosition:{x:.72,y:.54}}
const cats={orange:'meow.png',black:'meow2.png'}
const furryColors={white:'furry.png',blue:'furry-blue.png',green:'furry-green.png',red:'furry-red.png',yellow:'furry-yellow.png'}
const petSizes={small:.75,medium:1,large:1.4},petSizeNames={small:'Маленький',medium:'Обычный',large:'Большой'}
const furryColorNames={white:'Белый',blue:'Синий',green:'Зелёный',red:'Красный',yellow:'Жёлтый'}
const initial=[['Google','https://google.com'],['YouTube','https://youtube.com'],['GitHub','https://github.com'],['Википедия','https://ru.wikipedia.org']].map(([name,url])=>({name,url}))
function read(k,f){try{return JSON.parse(localStorage.getItem('meow.'+k))??f}catch{return f}}
function save(k,v){if(preview)return;try{localStorage.setItem('meow.'+k,JSON.stringify(v))}catch{notify('Сохранение недоступно')}}
const savedPrefs=read('prefs',{})
if(preview){const params=new URLSearchParams(location.search),themes={normal:'Обычная',dark:'Тёмная',winter:'Зимняя',summer:'Летняя',furry:'Фурри'};savedPrefs.theme=themes[params.get('theme')]||'Обычная';savedPrefs.lang=params.get('lang')==='ru'?'ru':'en'}
let prefs={...defaults,...savedPrefs,lang:savedPrefs.lang||window.meowSettings?.lang||'en'},marks=read('marks',[]),historyLog=read('history',[]),links=read('links',initial),t,timer,active,choice,options,updatePhase='idle',updatePending=false,updateStatusText='',downloadsItems=[],downloadsPopTimer=0,downloadsWasActive=false
if(['Светлая','Системная'].includes(prefs.theme))prefs.theme='Обычная'
if(!['Обычная','Тёмная','Зимняя','Летняя','Фурри'].includes(prefs.theme))prefs.theme=defaults.theme
if(!prefs.petPosition||!Number.isFinite(prefs.petPosition.x)||!Number.isFinite(prefs.petPosition.y))prefs.petPosition={...defaults.petPosition}
prefs.petPosition={x:Math.max(0,Math.min(1,prefs.petPosition.x)),y:Math.max(0,Math.min(1,prefs.petPosition.y))}
if(!cats[prefs.cat])prefs.cat=defaults.cat
if(!furryColors[prefs.furryColor])prefs.furryColor=defaults.furryColor
if(!petSizes[prefs.petSize])prefs.petSize=defaults.petSize
function tr(value){return translations[prefs.lang]?.[value]||value}
function catSrc(){return cats[prefs.cat]||cats.orange}
function furrySrc(){return furryColors[prefs.furryColor]||furryColors.white}
const themeCodes={'Обычная':'normal','Тёмная':'dark','Зимняя':'winter','Летняя':'summer','Фурри':'furry'}
function themeCode(){return themeCodes[prefs.theme]||'normal'}
function syncTheme(){nativeSend({cmd:'settings',theme:themeCode()==='normal'?'light':themeCode()})}
function darkTheme(){return themeCode()==='dark'}
const routes={newtab:['New Tab','plus'],settings:['Настройки','sliders'],'settings/appearance':['Внешний вид','theme'],'settings/search':['Поисковая система','find'],'settings/engine':['Page renderer','globe'],'settings/privacy':['Конфиденциальность','shield'],history:['История','clock'],bookmarks:['Закладки','bookmark'],about:['О Meow','about'],update:['Что нового','up'],guide:['Руководство по стилю','about'],engine:['Meow Engine','globe'],js:['JavaScript Lab','sliders']}
const home='meow://newtab',current=()=>t.entries[t.pos],route=u=>u.slice(7)
function tabRoute(u){
 const r=route(u)
 return u.startsWith('meow://')&&routes[r]&&(r.startsWith('settings')||r==='about')?'settings':r
}
const title=u=>tr(routes[tabRoute(u)]?.[0]||host(u)||'Страница не найдена')
const staticText=new WeakMap(),staticAttrs=new WeakMap()
let appliedLocale=null
function applyLocale(){
 if(appliedLocale===prefs.lang)return
 document.documentElement.lang=prefs.lang
 const walker=document.createTreeWalker(document.body,NodeFilter.SHOW_TEXT)
 while(walker.nextNode()){
  const node=walker.currentNode
  if(!staticText.has(node))staticText.set(node,node.nodeValue)
  const source=staticText.get(node),trimmed=source.trim()
  if(trimmed)node.nodeValue=source.replace(trimmed,tr(trimmed))
 }
 for(const node of document.querySelectorAll('[title],[placeholder],[aria-label]')){
  let originals=staticAttrs.get(node)
  if(!originals){originals={};staticAttrs.set(node,originals)}
  for(const name of ['title','placeholder','aria-label']){
   if(node.hasAttribute(name)){
    if(!(name in originals))originals[name]=node.getAttribute(name)
    node.setAttribute(name,tr(originals[name]))
   }
  }
 }
 appliedLocale=prefs.lang
}
function enginePage(u){return !!host(u)}
function catEnginePage(u){return !!host(u)||['meow://engine','meow://js'].includes(u.split('#')[0])}
function host(u){try{return /^https?:/.test(u)?new URL(u).hostname.replace(/^www\./,''):''}catch{return ''}}
Object.assign(translations.en,{'Совместимость YouTube':'YouTube compatibility','Использовать WebView для YouTube, видео, входа в аккаунт и действий на сайте':'Use WebView for YouTube, playback, account sign-in and site actions','YouTube работает в режиме совместимости WebView':'YouTube is using WebView compatibility mode'})
function compatibilitySite(u){const h=host(u);return h==='youtube.com'||h.endsWith('.youtube.com')||h==='youtu.be'||h==='youtube-nocookie.com'||h.endsWith('.youtube-nocookie.com')||h==='accounts.google.com'}
function rendererFor(u){return prefs.renderer==='catengine'&&prefs.videoCompatibility&&compatibilitySite(u)?'webview':prefs.renderer}
function displayAddress(u){return u===home?'':u}
function updatePageIndicator(u){
 const local=u.startsWith('meow://'),showLabel=local&&u!==home,compat=!local&&!!t?.compatibilityMode,indicator=$('info')
 indicator.innerHTML=local?'<img src="'+catSrc()+'" alt="">':icon('globe')
 if(showLabel)el(indicator,'span','','Meow')
 if(compat)el(indicator,'span','','WebView')
 indicator.classList.toggle('local',local)
 indicator.classList.toggle('internal-page',showLabel)
 indicator.classList.toggle('compat-page',compat)
 indicator.title=tr(compat?'YouTube работает в режиме совместимости WebView':local?'Локальная страница Meow':'О странице')
 indicator.setAttribute('aria-label',indicator.title)
}
function parse(v,search=true){
 v=v.trim();if(!v)return ''
 if(/^meow:\/\//i.test(v))return v.toLowerCase().replace(/\/$/,'')
 try{if(/^(https?:\/\/|localhost[/:]?|[^\s/:]+\.[\p{L}\d-]{2,}([/:?#]|$))/iu.test(v)){let u=new URL(/^https?:/i.test(v)?v:'https://'+v);if(['https:','http:'].includes(u.protocol)&&!u.username&&!u.password){
 if(prefs.renderer==='catengine'&&u.protocol==='https:'&&['duckduckgo.com','www.duckduckgo.com'].includes(u.hostname)&&u.pathname==='/'&&u.searchParams.has('q')){u.hostname='html.duckduckgo.com';u.pathname='/html/'}
 return u.href
 }}}catch{}
 const endpoint=prefs.renderer==='catengine'&&prefs.engine==='DuckDuckGo'?'https://html.duckduckgo.com/html/?q=':engines[prefs.engine]
 return search?endpoint+encodeURIComponent(v):''
}
function el(parent,tag,cls='',txt=''){let n=document.createElement(tag);n.className=cls;n.textContent=tr(txt);parent.append(n);return n}
function button(p,name,ico,fn,cls=''){let b=el(p,'button',cls);if(ico)b.innerHTML=icon(ico);if(name)el(b,'span','',name);b.onclick=fn;return b}
function small(p,name,ico,fn){let b=button(p,'',ico,fn,'mini');b.title=tr(name);b.setAttribute('aria-label',b.title);return b}
function notify(s,duration=2200){clearTimeout(timer);$('toast').textContent=tr(s);$('toast').hidden=false;timer=setTimeout(()=>$('toast').hidden=true,duration)}

let sentOverlay='[]'
// Форма питомца по альфа-каналу: нативная страница вырезается только под самим котом,
// а не под прямоугольником картинки — иначе вокруг него виден фон окна.
let petMask=null
function petGeometry(pet){
 const r=pet.getBoundingClientRect(),nw=pet.naturalWidth||1,nh=pet.naturalHeight||1
 const scale=Math.min(r.width/nw,r.height/nh),w=nw*scale,h=nh*scale
 return {x:r.x+(r.width-w)/2,y:r.y+(r.height-h)/2,w,h}
}
function buildPetMask(pet,g){
 if(!pet.complete||!pet.naturalWidth||g.w<2||g.h<2)return null
 const W=Math.min(400,Math.max(2,Math.round(g.w))),H=Math.min(400,Math.max(2,Math.round(g.h))),key=pet.currentSrc+'|'+W+'x'+H
 if(petMask?.key===key)return petMask
 try{
  const canvas=document.createElement('canvas');canvas.width=W;canvas.height=H
  const ctx=canvas.getContext('2d',{willReadFrequently:true});ctx.drawImage(pet,0,0,W,H)
  const px=ctx.getImageData(0,0,W,H).data,bits=new Uint8Array(W*H),step=2,open=new Map(),rects=[]
  for(let y=0;y<H;y++){
   const seen=new Set()
   for(let x=0;x<W;){
    if(px[(y*W+x)*4+3]<96){x++;continue}
    let end=x;while(end<W&&px[(y*W+end)*4+3]>=96){bits[y*W+end]=1;end++}
    if(y%step===0){const id=x+':'+end;seen.add(id);const r=open.get(id);if(r)r[3]+=step;else open.set(id,[x,y,end-x,step])}
    x=end
   }
   if(y%step===0)for(const [id,r] of open)if(!seen.has(id)){rects.push(r);open.delete(id)}
  }
  for(const r of open.values())rects.push(r)
  petMask={key,W,H,bits,rects}
 }catch{petMask={key,W,H,bits:null,rects:null}}
 return petMask
}
function petShape(){
 const pet=$('furry-pet');if(!pet||pet.hidden)return []
 const g=petGeometry(pet);if(!(g.w>0&&g.h>0))return []
 const m=buildPetMask(pet,g)
 if(!m?.rects||m.rects.length>600)return [[g.x,g.y,g.w,g.h].map(v=>Math.round(v*100)/100)]
 const sx=g.w/m.W,sy=g.h/m.H
 return m.rects.map(([x,y,w,h])=>[g.x+x*sx,g.y+y*sy,w*sx,h*sy].map(v=>Math.round(v*100)/100))
}
// Точка принадлежит коту, только если под ней непрозрачный пиксель картинки.
function petHit(x,y){
 const pet=$('furry-pet');if(!pet||pet.hidden)return false
 const g=petGeometry(pet);if(x<g.x||y<g.y||x>=g.x+g.w||y>=g.y+g.h)return false
 const m=buildPetMask(pet,g);if(!m?.bits)return true
 const mx=Math.min(m.W-1,Math.floor((x-g.x)/g.w*m.W)),my=Math.min(m.H-1,Math.floor((y-g.y)/g.h*m.H))
 return m.bits[my*m.W+mx]===1
}
function updateOverlay(){
 if(!desktop)return
 const rects=[menu,pageContextMenu,$('matches'),...document.querySelectorAll('dialog[open]')].filter(node=>!node.hidden).map(node=>{const r=node.getBoundingClientRect();return {x:r.x,y:r.y,width:r.width,height:r.height}})
 const shape=petShape()
 const serialized=JSON.stringify([rects,shape])
 if(serialized===sentOverlay)return
 sentOverlay=serialized;nativeSend({cmd:'ui-overlay',rects,shape})
}
function dismiss(){if(active)active.setAttribute('aria-expanded','false');active?.removeAttribute('aria-activedescendant');active=null;choice=-1;$('matches').hidden=true;$('list').replaceChildren();$('links').hidden=!prefs.links;updateOverlay()}
const motionEnabled=()=>prefs.motion&&!matchMedia('(prefers-reduced-motion: reduce)').matches
let menuCloseTimer
function hide(){
 dismiss();menu.anchor?.setAttribute('aria-expanded','false');menu.anchor=null
 if(menu.hidden||menu.classList.contains('dismissed'))return
 menu.inert=true
 const finish=()=>{menu.hidden=true;menu.classList.remove('dismissed');updateOverlay()}
 if(motionEnabled()){menu.classList.add('dismissed');menuCloseTimer=setTimeout(finish,140)}else finish()
}
function popup(anchor,rows,left=false){
 let same=!menu.hidden&&menu.anchor===anchor;hide();if(same)return
 clearTimeout(menuCloseTimer);menu.classList.remove('dismissed');menu.inert=false
 menu.anchor=anchor;anchor.setAttribute('aria-expanded','true');menu.replaceChildren();menu.hidden=false
 rows.forEach(([name,i,fn])=>{if(name==='heading'){el(menu,'div','menu-label',i);return}if(!name)return el(menu,'hr');let b=button(menu,name,i,()=>{hide();fn()});b.disabled=!fn;b.setAttribute('role','menuitem');if(name==='Размер окна')b.classList.add('window-only')})
 let r=anchor.getBoundingClientRect(),f=$('frame').getBoundingClientRect()
 menu.style.left=Math.max(5,Math.min(f.width-menu.offsetWidth-6,(left?r.left:r.right-menu.offsetWidth)-f.left))+'px'
 menu.style.top=Math.max(4,Math.min(f.height-menu.offsetHeight-5,r.bottom-f.top+6))+'px'
 updateOverlay()
 menu.querySelector('button:not(:disabled)')?.focus({preventScroll:true})
}
let pageContext={}
function hidePageContext(){
 if(pageContextMenu.hidden)return
 pageContextMenu.hidden=true;pageContextMenu.replaceChildren();pageContext={};updateOverlay()
}
async function copyPageText(value){
 try{await navigator.clipboard.writeText(value);notify('Скопировано')}
 catch{notify('Нажмите Ctrl+C')}
}
function openPageContext(details){
 hide();const context={...details};pageContext=context
 pageContextMenu.replaceChildren()
 const add=(name,glyph,action)=>{const item=button(pageContextMenu,name,glyph,()=>{hidePageContext();action()});item.setAttribute('role','menuitem')}
 const separator=()=>pageContextMenu.append(document.createElement('hr'))
 add('Назад','back',()=>window.meowBrowserCommand('back'))
 add('Вперёд','forward',()=>window.meowBrowserCommand('forward'))
 add('Обновить','reload',()=>window.meowBrowserCommand('reload'))
 if(context.selection||context.link||context.image)separator()
 if(context.selection){
  add('Копировать выделенное','copy',()=>copyPageText(context.selection))
  add('Найти выделенный текст','find',()=>showFindBar(context.selection))
 }
 if(context.link){
  add('Открыть ссылку в новой вкладке','external',()=>nativeSend({cmd:'page-context-open',url:context.link}))
  add('Копировать адрес ссылки','copy',()=>copyPageText(context.link))
 }
 if(context.image){
  add('Открыть изображение в новой вкладке','external',()=>nativeSend({cmd:'page-context-open',url:context.image}))
  add('Копировать адрес изображения','copy',()=>copyPageText(context.image))
 }
 separator()
 add('Выбрать всё','check',()=>nativeSend({cmd:'page-context-select-all'}))
 pageContextMenu.hidden=false
 requestAnimationFrame(()=>{
  const frame=$('frame').getBoundingClientRect(),width=pageContextMenu.offsetWidth,height=pageContextMenu.offsetHeight
  pageContextMenu.style.left=Math.max(6,Math.min(frame.width-width-6,context.x-frame.left))+'px'
  pageContextMenu.style.top=Math.max(6,Math.min(frame.height-height-6,context.y-frame.top))+'px'
  updateOverlay();pageContextMenu.querySelector('button')?.focus({preventScroll:true})
 })
}
pageContextMenu.onkeydown=e=>{
 const items=[...pageContextMenu.querySelectorAll('button:not(:disabled)')],index=items.indexOf(document.activeElement)
 if(!items.length||!['ArrowUp','ArrowDown','Home','End'].includes(e.key))return
 e.preventDefault();const next=e.key==='Home'?0:e.key==='End'?items.length-1:(index+(e.key==='ArrowUp'?-1:1)+items.length)%items.length;items[next].focus()
}
function showDialog(dialog){
 if(dialog.open)return
 dialog.classList.remove('dismissed');dialog.showModal();updateOverlay()
}
function dismissDialog(dialog,after=()=>{}){
 if(!dialog.open||dialog.classList.contains('dismissed'))return
 const finish=()=>{dialog.close();dialog.classList.remove('dismissed');updateOverlay();after()}
 if(motionEnabled()){dialog.classList.add('dismissed');setTimeout(finish,150)}else finish()
}
for(const dialog of [$('modal'),$('confirmation')]){
 dialog.addEventListener('cancel',e=>{e.preventDefault();dismissDialog(dialog)})
 dialog.addEventListener('close',updateOverlay)
}
function persist(){
 const restorable=tabs.filter(tab=>!(tab.releaseNotice&&tab.entries[tab.pos]==='meow://update'))
 save('session',prefs.restore&&restorable.length?{tabs:restorable,index:Math.max(0,restorable.indexOf(t))}:null)
}
function fresh(u=home){return {entries:[u],pos:0,draft:'',pinned:false}}
function create(u=home,obj=fresh(u)){if(tabs.length>=512){notify('Достигнут предел вкладок');return}tabs.push(obj);if(obj.pinned)tabs.sort((a,b)=>Number(b.pinned)-Number(a.pinned));t=obj;draw();if(u===home&&innerWidth>760&&window===window.top)q.focus({preventScroll:true})}
function remove(x){let i=tabs.indexOf(x);if(i<0)return;closed.unshift(x);closed.splice(12);tabs.splice(i,1);if(!tabs.length){persist();if(desktop?.window)desktop.window('close');else window.close();return}if(x===t)t=tabs[Math.min(i,tabs.length-1)];draw();persist()}
// Закрывает сразу несколько вкладок; все они попадают в список «Вернуть закрытую».
function closeTabs(keep,test){
 const doomed=tabs.filter(test);if(!doomed.length)return
 closed.unshift(...doomed.reverse());closed.splice(12)
 for(const x of doomed)tabs.splice(tabs.indexOf(x),1)
 if(!tabs.includes(t))t=keep
 draw();notify(tr('Закрыто вкладок')+': '+doomed.length)
}
function reopen(){if(closed.length)create('',closed.shift())}
function switchTab(x){if(x===t)return;t=x;draw()}
function tabMenu(node,x){popup(node,[[x.pinned?'Открепить':'Закрепить','pin',()=>{x.pinned=!x.pinned;tabs.sort((a,b)=>Number(b.pinned)-Number(a.pinned));renderTabs();persist()}],['Дублировать','copy',()=>create(x.entries[x.pos])],['Закрыть вкладку','x',()=>remove(x)],['Закрыть остальные','x',tabs.some(o=>o!==x&&!o.pinned)?()=>closeTabs(x,o=>o!==x&&!o.pinned):null],['Закрыть вкладки справа','x',tabs.slice(tabs.indexOf(x)+1).some(o=>!o.pinned)?()=>closeTabs(x,o=>tabs.indexOf(o)>tabs.indexOf(x)&&!o.pinned):null],['Вернуть закрытую','reload',closed.length?reopen:null]],true)}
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
  const visualRoute=tabRoute(u),visualUrl=visualRoute==='settings'?'meow://settings':u
  const displayed=visualRoute!=='settings'&&x.titleURL===u&&x.pageTitle?x.pageTitle:title(u)
  if(n.url!==visualUrl||n.pin!==x.pinned||n.displayed!==displayed||n.cat!==catSrc()){
   n.url=visualUrl;n.pin=x.pinned;n.displayed=displayed;n.cat=catSrc()
   b.innerHTML=x.pinned?icon('pin'):u===home?'<img src="'+catSrc()+'" draggable="false" alt="">':icon(routes[visualRoute]?.[1]||'globe')
   el(b,'span','',displayed);b.title=displayed;b.setAttribute('aria-label',b.title)
  }
  n.classList.toggle('internal',u.startsWith('meow://'))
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
 if(preview)return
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
function applyCat(){
 const furry=themeCode()==='furry',src=furry?furrySrc():catSrc(),logo=$('logo'),fav=document.querySelector('link[rel~="icon"]')
 if(logo&&logo.getAttribute('src')!==src)logo.setAttribute('src',src)
 if(logo){logo.classList.toggle('furry-logo',furry);logo.hidden=furry&&!!prefs.pet;logo.alt=furry?'Furry mascot':'Meow'}
 if(fav&&fav.getAttribute('href')!==catSrc())fav.setAttribute('href',catSrc())
}
function positionFurryPet(){
 const pet=$('furry-pet'),frame=$('frame');if(!pet||pet.hidden)return
 const bounds=frame.getBoundingClientRect(),maxX=Math.max(0,bounds.width-pet.offsetWidth),maxY=Math.max(0,bounds.height-pet.offsetHeight)
 const pos=prefs.petPosition||defaults.petPosition
 const left=Math.max(0,Math.min(maxX,(Number(pos.x)||0)*maxX)),top=Math.max(0,Math.min(maxY,(Number(pos.y)||0)*maxY))
 pet.style.left=left+'px';pet.style.top=top+'px'
}
function syncFurryPet(){
 const pet=$('furry-pet');if(!pet)return
 pet.hidden=!(themeCode()==='furry'&&!!prefs.pet)
 if(pet.getAttribute('src')!==furrySrc())pet.setAttribute('src',furrySrc())
 if(!pet.hidden)positionFurryPet()
 updateOverlay()
}
function apply(){
 applyLocale();applyCat()
 const theme=themeCode(),dark=theme==='dark'
 document.documentElement.style.setProperty('--pet-scale',String(petSizes[prefs.petSize]||1))
 document.documentElement.dataset.theme=theme
 document.documentElement.classList.toggle('remote-pet',!!desktop&&!!t&&!!host(current())&&theme==='furry'&&!!prefs.pet)
 const guide=document.querySelector('.guide-frame')
 if(guide?.contentDocument){
  guide.contentDocument.documentElement.dataset.theme=document.documentElement.dataset.theme
  const demo=guide.contentDocument.querySelector('#preview')?.contentDocument
  if(demo)demo.documentElement.dataset.theme=document.documentElement.dataset.theme
 }
 desktop?.caption?.(dark);document.documentElement.classList.toggle('still',!prefs.motion);$('home').hidden=!prefs.home;$('links').hidden=!prefs.links;syncFurryPet()
 $('extra').title=tr('Поиск ·')+' '+prefs.engine;$('extra').setAttribute('aria-label',$('extra').title)
}
function star(){let on=marks.some(x=>x.url===current());$('fav').classList.toggle('marked',on);$('fav').title=tr(on?'Удалить закладку':'Добавить закладку');$('fav').setAttribute('aria-label',$('fav').title)}
function draw(){
 closeEngineMedia();
 hide();apply();renderTabs();persist();let u=current(),r=route(u)
 const renderer=rendererFor(u);t.compatibilityMode=!!host(u)&&prefs.renderer==='catengine'&&renderer==='webview';t.renderMode=renderer
 a.value=displayAddress(u);updatePageIndicator(u);q.value=t.draft;star();$('back').disabled=!t.pos;$('forward').disabled=t.pos===t.entries.length-1
 document.title=title(u)+' · Meow';const useCat=!!desktop&&renderer==='catengine'&&catEnginePage(u)
 page.classList.toggle('guide-page',r==='guide')
 const oldShell=page.querySelector(':scope > .shell'),reuseSettings=oldShell&&r.startsWith('settings')&&routes[r]&&oldShell.dataset.settingsRoute!==r&&oldShell.dataset.locale===prefs.lang
 $('start').hidden=u!==home||useCat;page.hidden=u===home&&!useCat;if(!reuseSettings)page.replaceChildren();page.scrollTop=0
 page.classList.toggle('remote',!!desktop&&(enginePage(u)||useCat))
 if(desktop){
   currentEpoch++;
   const historyMode=t.engineHistory||''
   t.engineHistory=''
   desktop.show(tabId(t),useCat?u:host(u)?u:'',tabs.map(tabId),currentEpoch,renderer,historyMode,darkTheme()? 'dark':'light')
   requestAnimationFrame(measureNativeView)
   if(useCat){showCatEnginePage(u);return}
   if(host(u))return
 }
 if(u===home){renderLinks();if(t.draft)suggest(q);return}
 if(r.startsWith('settings')&&routes[r])settings(r,reuseSettings?oldShell:null)
 else if(['history','bookmarks'].includes(r))collection(r)
 else if(r==='about')aboutPage()
 else if(r==='update')updatePage()
 else if(r==='guide')guidePage()
 else if(['engine','js'].includes(r)){
 const box=el(page,'div','message');box.innerHTML=icon('globe')
 el(box,'h1','',title(u));el(box,'p','',tr('Эта страница отображается экспериментальным CatEngine. Выберите CatEngine в настройках движка страниц, чтобы открыть её.'))
 button(box,'Открыть настройки движка','sliders',()=>visit('meow://settings/engine'),'primary')
 button(box,'На главную страницу','home',()=>visit(home))
 }
 else{
 const box=el(page,'div','message');box.innerHTML=icon(host(u)?'external':'about')
 el(box,'h1','',title(u)); el(box,'p','',host(u)?'Сайт отображается в области страницы Meow.':'Такой внутренней страницы нет.')
 if(host(u)){el(box,'code','',u);button(box,'Открыть ещё раз','external',()=>openExternal(u),'primary')}
 button(box,'На главную страницу','home',()=>visit(home))
 }
}
function filterField(parent){
 const wrap=el(parent,'div','filter-wrap')
 wrap.innerHTML=icon('find')
 return el(wrap,'input','filter')
}
function aboutPage(){
 const shell=el(page,'div','about-page'),identity=el(shell,'div','about-identity'),mark=el(identity,'img','about-logo')
 mark.src=catSrc();mark.alt='Meow'
 const name=el(identity,'div')
 el(name,'h1','','Meow Browser')
 el(name,'p','about-build','v'+(desktop?.version||'0.16.1')+' · build '+(desktop?.build||16))
 if(desktop){
  const card=el(shell,'div','about-update-card'),detail=el(card,'div','about-update-detail')
  el(detail,'h2','','Обновления')
  const status=el(detail,'p','about-update-status',updateStatusText||(!desktop.updateSupported?'Автообновление сейчас доступно только в Windows.':'Проверяйте наличие новых версий браузера.'))
  status.id='about-update-status';status.setAttribute('role','status')
  button(card,'Проверить обновления','reload',()=>checkForUpdates(false),'primary').disabled=!desktop.updateSupported
 }
 const links=el(shell,'div','about-links')
 button(links,'Что нового','up',()=>visit('meow://update'),'soft')
 button(links,'Руководство по стилю','about',()=>visit('meow://guide'),'soft about-guide')
}
const newsRequests=new Set(),newsResults=new Map()
function newsKey(lang){return 'releaseNews.'+(desktop?.version||'0.16.1')+'.'+lang}
function appendReleaseHighlights(target,html){
 const template=document.createElement('template');template.innerHTML=html
 const source=template.content.querySelector('main')
 if(!source||source.dataset.version!==(desktop?.version||'0.16.1'))return false
 const allowed=new Set(['SECTION','ARTICLE','H2','H3','H4','P','UL','OL','LI','STRONG','EM','CODE','PRE','BR'])
 let count=0
 function append(parent,node,depth){
  if(++count>400||depth>12)return
  if(node.nodeType===Node.TEXT_NODE){parent.append(document.createTextNode(node.textContent));return}
  if(node.nodeType!==Node.ELEMENT_NODE||!allowed.has(node.tagName))return
  const child=document.createElement(node.tagName.toLowerCase());parent.append(child)
  for(const nested of node.childNodes)append(child,nested,depth+1)
 }
 for(const child of source.childNodes)append(target,child,0)
 return !!target.querySelector('h2,h3,p,li')
}
function updatePage(){
 const shell=el(page,'div','news-page'),hero=el(shell,'div','news-hero'),copy=el(hero,'div')
 el(copy,'span','news-version',tr('Браузер обновлён')+' · v'+(desktop?.version||'0.16.1'))
 el(copy,'h1','','Meow стал ещё лучше');el(copy,'p','','Вы используете последнюю установленную версию.')
 button(copy,'Начать работу','home',()=>visit(home),'primary')
 const mark=el(hero,'img','news-logo');mark.src=catSrc();mark.alt='Meow'
 const content=el(shell,'div','news-content');content.id='release-highlights'
 renderReleaseNews()
}
function renderReleaseNews(){
 const content=$('release-highlights');if(!content)return
 const key=newsKey(prefs.lang),cached=read(key,null),result=newsResults.get(key)||cached
 content.replaceChildren()
 if(result?.html&&appendReleaseHighlights(content,result.html))return
 if(result||!desktop){content.replaceChildren();el(content,'p','news-card','Описание этого выпуска пока недоступно.');return}
 el(content,'p','news-card','Загружаем новинки выпуска…')
 if(!newsRequests.has(key)){newsRequests.add(key);nativeSend({cmd:'update-news',lang:prefs.lang})}
}
function setUpdateStatus(text){
 updateStatusText=text
 const status=$('about-update-status')
 if(status)status.textContent=tr(text||'Проверяйте наличие новых версий браузера.')
}
function setUpdateDialog(status,action,actionVisible=true,disabled=false){
 $('update-status').textContent=tr(status)
 const button=$('update-action')
 button.textContent=tr(action)
 button.hidden=!actionVisible
 button.disabled=disabled
}
function setUpdateProgress(percent){
 const value=Math.max(0,Math.min(100,percent));$('update-progress-fill').style.width=value+'%';$('update-progress-track').setAttribute('aria-valuenow',String(Math.round(value)))
}
function setUpdateBadge(visible){$('update-badge').hidden=!visible}
function showUpdateDialog(){
 hide()
 if($('modal').open||$('confirmation').open){updatePending=true;notify('Найдено обновление');return}
 const dialog=$('update-dialog')
 showDialog(dialog)
 requestAnimationFrame(updateOverlay)
}
function checkForUpdates(silent){
 if(['downloading','installing','cancelling'].includes(updatePhase)){if(!silent)showUpdateDialog();return}
 updatePhase='checking'
 $('update-later').disabled=false
 setUpdateStatus('Проверка обновлений…')
 $('update-title').textContent=tr('Обновление Meow Browser')
 $('update-version').textContent=''
 $('update-notes').hidden=true
 $('update-notes-label').hidden=true
 $('update-progress-track').hidden=true
 $('update-progress-label').hidden=true
 setUpdateDialog('Проверка обновлений…','',false,true)
 if(!silent)showUpdateDialog()
 nativeSend({cmd:'update-check',silent})
}
function closeUpdateDialog(){
 if(updatePhase==='installing')return
 if(updatePhase==='downloading'||updatePhase==='cancelling'){
  updatePhase='cancelling'
  nativeSend({cmd:'update-cancel'})
 }
 const dialog=$('update-dialog')
 dismissDialog(dialog)
 updateOverlay()
}
function handleUpdateMessage(message){
 if(!message||typeof message.type!=='string')return
 if(message.type==='news'&&['ru','en'].includes(message.lang)){
  const key=newsKey(message.lang),result=typeof message.html==='string'&&message.html.length<=131072?{html:message.html}:{error:true}
  newsRequests.delete(key);newsResults.set(key,result)
  if(result.html)save(key,result)
  if(message.lang===prefs.lang)renderReleaseNews()
  return
 }
 if(message.type==='checking'){
  updatePhase='checking'
  $('update-later').disabled=false
  setUpdateStatus('Проверка обновлений…')
  setUpdateDialog('Проверка обновлений…','',false,true)
  return
 }
 if(message.type==='available'){
  updatePhase='available'
  $('update-later').disabled=false
  const version=typeof message.version==='string'?message.version:''
  $('update-title').textContent=tr('Найдено обновление')
  $('update-version').textContent=version?'v'+version:''
  const notes=$('update-notes')
  notes.textContent=typeof message.notes==='string'?message.notes:''
  notes.hidden=!notes.textContent.trim()
  $('update-notes-label').hidden=notes.hidden
  $('update-progress-track').hidden=true
  $('update-progress-label').hidden=true
  const size=Number(message.size)
  const suffix=Number.isFinite(size)&&size>0?' · '+(size/1048576).toFixed(1)+' MB':''
  const status=tr('Найдено обновление')+(version?' · v'+version:'')+suffix
  setUpdateStatus(status)
  setUpdateDialog(status,'Скачать и установить',true)
  setUpdateBadge(true)
  if(!message.silent)showUpdateDialog()
  return
 }
 if(message.type==='up-to-date'){
  setUpdateBadge(false)
  updatePhase='up-to-date'
  $('update-later').disabled=false
  setUpdateStatus('Обновлений нет. У вас последняя версия.')
  $('update-title').textContent=tr('Обновление Meow Browser')
  $('update-version').textContent=''
  $('update-notes').hidden=true
  $('update-notes-label').hidden=true
  $('update-progress-track').hidden=true
  $('update-progress-label').hidden=true
  setUpdateDialog('Обновлений нет. У вас последняя версия.','',false)
  if(!message.silent)showUpdateDialog()
  return
 }
 if(message.type==='downloading'){
  updatePhase='downloading'
  $('update-later').disabled=false
  $('update-title').textContent=tr('Загрузка обновления…')
  setUpdateProgress(0)
  $('update-progress-track').hidden=false
  $('update-progress-label').hidden=false
  $('update-progress-label').textContent='0%'
  setUpdateDialog('Загрузка обновления…','',false)
  showUpdateDialog()
  return
 }
 if(message.type==='progress'){
  const total=Number(message.total),downloaded=Number(message.downloaded)
  const percent=total>0?Math.min(100,downloaded/total*100):0
  setUpdateProgress(percent)
  $('update-progress-label').textContent=percent.toFixed(0)+'% · '+(downloaded/1048576).toFixed(1)+' / '+(total/1048576).toFixed(1)+' MB'
  return
 }
 if(message.type==='installing'){
  setUpdateBadge(false)
  updatePhase='installing'
  $('update-later').disabled=true
  setUpdateDialog('Установка обновления. Meow Browser перезапустится.','',false,true)
  $('update-title').textContent=tr('Обновление Meow Browser')
  return
 }
 if(message.type==='canceled'){
  updatePhase='available'
  setUpdateStatus('Загрузка обновления отменена.')
  setUpdateDialog('Загрузка обновления отменена.','Скачать и установить')
  $('update-progress-track').hidden=true;$('update-progress-label').hidden=true
  return
 }
 if(message.type==='error'){
  updatePhase='error'
  $('update-later').disabled=false
  const error=typeof message.message==='string'?message.message.slice(0,600):'Update failed.'
  setUpdateStatus(error)
  $('update-title').textContent=tr('Обновление Meow Browser')
  $('update-version').textContent=''
  $('update-progress-track').hidden=true
  $('update-progress-label').hidden=true
  $('update-notes').hidden=true
  $('update-notes-label').hidden=true
  setUpdateDialog(error,'Проверить ещё раз',true)
  if(!message.silent)showUpdateDialog()
 }
}
$('update-badge').onclick=()=>showUpdateDialog()
$('update-action').onclick=()=>{if(updatePhase==='error'){checkForUpdates(false);return}if(updatePhase==='available'){updatePhase='downloading';setUpdateDialog('Загрузка обновления…','',false);nativeSend({cmd:'update-install'})}}
$('update-later').onclick=closeUpdateDialog
$('update-dialog').addEventListener('cancel',event=>{event.preventDefault();closeUpdateDialog()})
$('update-dialog').addEventListener('close',updateOverlay)
const showPendingUpdate=()=>{if(updatePending){updatePending=false;showUpdateDialog()}}
$('modal').addEventListener('close',showPendingUpdate)
$('confirmation').addEventListener('close',showPendingUpdate)
window.addEventListener('resize',updateOverlay)
window.meowUpdateEvent=handleUpdateMessage
function guidePage(){
 const top=el(page,'div','guide-top')
 button(top,'К продукту','back',()=>visit('meow://about'),'soft')
 el(top,'h1','','Руководство по стилю')
 const frame=el(page,'iframe','guide-frame')
 const url=new URL('guide.html',location.href)
 url.searchParams.set('theme',document.documentElement.dataset.theme)
 url.searchParams.set('lang',prefs.lang)
 frame.src=url.href
 frame.title=tr('Руководство по стилю')
}
function settings(r,existing=null){
 const shell=existing||el(page,'div','shell'),rail=existing?.querySelector('.rail')||el(shell,'div','rail')
 if(!existing){
  const brand=el(rail,'div','rail-brand'),mark=el(brand,'img');mark.src=catSrc();mark.alt='';el(brand,'span','','Meow')
  for(const key of ['settings','settings/appearance','settings/search','settings/engine','settings/privacy','about']){
   const [name,i]=routes[key],item=button(rail,key==='settings'?'Основные':name,i,()=>visit('meow://'+key));item.dataset.route=key
   if(key==='settings'){
    const logo=document.createElement('img');logo.src=catSrc();logo.alt='';logo.className='rail-icon';item.querySelector('svg')?.replaceWith(logo)
   }
  }
 }
 shell.dataset.settingsRoute=r;shell.dataset.locale=prefs.lang
 for(const item of rail.querySelectorAll('button[data-route]')){
  const selected=item.dataset.route===r;item.classList.toggle('chosen',selected)
  if(selected)item.setAttribute('aria-current','page');else item.removeAttribute('aria-current')
 }
 shell.querySelector(':scope > .body')?.remove();const body=el(shell,'div','body')
 el(body,'h1','',r==='settings'?'Основные':routes[r][0])
 const filter=filterField(body);filter.placeholder=tr('Найти настройку');filter.setAttribute('aria-label',filter.placeholder)
 let rows=[
 ['settings','restore','Восстанавливать вкладки','Открывать последнюю сессию при запуске'],
 ['settings','lang','Язык','Язык интерфейса браузера',['en','ru']],
 ['settings/appearance','theme','Тема','Цветовая палитра и сезонные детали оформления',['Обычная','Тёмная','Зимняя','Летняя','Фурри']],
 ['settings/appearance','pet','Питомец','Показывать питомца поверх страниц и перемещать его по окну браузера'],
 ['settings/appearance','furryColor','Цвет фурри','Цвет маскота и питомца в теме «Фурри»',Object.keys(furryColors)],
 ['settings/appearance','petSize','Размер питомца','Насколько крупно показывать питомца',Object.keys(petSizes)],
 ['settings/appearance','cat','Коты','Выберите кота в браузере',['orange','black']],
 ['settings/appearance','motion','Отклик кнопок','Плавная подсветка при наведении и нажатии'],
 ['settings/appearance','tabMotion','Анимация вкладок','Плавное открытие и закрытие'],
 ['settings/appearance','links','Быстрые ссылки','Показывать под строкой поиска'],
 ['settings/appearance','home','Кнопка «Домой»','Показывать на панели навигации'],
 ['settings/search','engine','Поисковая система','Для обеих строк ввода',Object.keys(engines)],
 ['settings/engine','renderer','Движок страниц','Выберите, чем отображать сайты и страницы движка',['webview','catengine']],
 ['settings/engine','videoCompatibility','Совместимость YouTube','Использовать WebView для YouTube, видео, входа в аккаунт и действий на сайте'],
 ['settings/search','suggest','Подсказки','Использовать историю, закладки и варианты запроса'],
 ['settings/privacy','keep','Сохранять историю','До 250 последних переходов на этом устройстве'],
 ['settings/privacy','clear','Очистить историю','Закладки и открытые вкладки сохранятся'],
 ['settings','reset','Сбросить настройки','Закладки и быстрые ссылки сохранятся']]
 let group=el(body,'div','group')
 function show(){
 group.replaceChildren()
 for(let [key,k,name,desc,values] of rows){
 if(filter.value?!((tr(name)+' '+tr(desc)).toLowerCase().includes(filter.value.toLowerCase())):key!==r)continue
 let row=el(group,'div','setting'),txt=el(row,'div');el(txt,'strong','',name);el(txt,'small','',desc)
 row.dataset.setting=k;row.hidden=(k==='pet'||k==='furryColor'||k==='petSize')&&themeCode()!=='furry'
 let control
 if(values){
  control=el(row,'select')
  for(let v of values){
   const label=k==='lang'?(v==='en'?'English':'Русский'):k==='renderer'?(v==='webview'?'WebView engine':'Experimental CatEngine'):k==='cat'?(v==='orange'?'Рыжий':'Чёрный'):k==='furryColor'?tr(furryColorNames[v]):k==='petSize'?tr(petSizeNames[v]):k==='theme'?tr(v):v
   const option=el(control,'option','',label);option.value=v
  }
  control.value=prefs[k];control.onchange=()=>change(control.value)
 }
 else if(k in prefs){control=button(row,'','',()=>change(!prefs[k]),'switch');control.setAttribute('role','switch');control.setAttribute('aria-checked',prefs[k])}
 else{control=button(row,k==='clear'?'Очистить':'Сбросить','',()=>{
  if(k==='clear')confirmAction('Очистить историю?','Закладки и открытые вкладки сохранятся.', 'Очистить',clearLog)
  else confirmAction('Сбросить настройки?','Закладки и быстрые ссылки сохранятся.', 'Сбросить',()=>{prefs={...defaults};save('prefs',prefs);syncTheme();draw();notify('Настройки сброшены')})
 },'soft')}
 control.setAttribute('aria-label',tr(name))
 function change(value){
  prefs[k]=value;save('prefs',prefs);persist()
  if(k==='lang'){
   nativeSend({cmd:'settings',lang:value})
   draw();return
  }
  if(k==='cat'){draw();return}
   if(k==='pet'){apply();control.setAttribute('aria-checked',String(value));return}
   if(k==='furryColor'||k==='petSize'){apply();return}
   if(k==='theme'){syncTheme();apply();group.querySelectorAll('[data-setting="pet"],[data-setting="furryColor"],[data-setting="petSize"]').forEach(node=>{node.hidden=themeCode()!=='furry'});return}
  if(k==='renderer'){
   draw()
   if(value==='catengine')notify('Экспериментальный движок может отображать сайты неполно')
   return
  }
  if(k==='videoCompatibility'){draw();return}
  apply();if(!values)control.setAttribute('aria-checked',value)
 }
 }
 if(!group.querySelector(':scope > :not([hidden])'))el(group,'p','empty','Ничего не найдено')
 }
 filter.oninput=show;show()
 if(r==='settings'){for(let k of ['bookmarks','history'])button(body,routes[k][0],routes[k][1],()=>visit('meow://'+k),'jump')}
 if(r==='settings/engine')el(body,'p','note','Медленный экспериментальный движок')
 if(r==='settings/privacy')el(body,'p','note','Очистка журнала Meow не удаляет историю внешнего браузера. При включённом восстановлении сессии адреса вкладок и черновики сохраняются отдельно.')
}
function confirmAction(title,description,action,callback){
 hide();const dialog=$('confirmation');$('confirm-title').textContent=tr(title);$('confirm-text').textContent=tr(description);$('confirm-action').textContent=tr(action);showDialog(dialog);$('confirm-cancel').focus()
 $('confirm').onsubmit=e=>{e.preventDefault();dismissDialog(dialog,callback)}
}
$('confirm-cancel').onclick=()=>dismissDialog($('confirmation'))
function clearLog(){historyLog=[];save('history',[]);notify('История Meow очищена')}
function collection(r){
 let saved=r==='bookmarks',body=el(page,'div','body collection '+r),top=el(body,'div','top')
 el(top,'h1','',routes[r][0]);button(top,saved?'Добавить':'Очистить',saved?'plus':'x',()=>{if(saved)edit(marks);else confirmAction('Очистить историю?','Закладки и открытые вкладки сохранятся.','Очистить',()=>{clearLog();show()})},saved?'primary':'soft')
 let f=filterField(body);f.placeholder=tr(saved?'Поиск по закладкам':'Поиск в истории');f.setAttribute('aria-label',f.placeholder)
 let group=el(body,'div','group')
 function show(){
 group.replaceChildren();let data=saved?marks:historyLog
 for(let x of data.filter(x=>(x.name+' '+x.url).toLowerCase().includes(f.value.toLowerCase()))){
 let line=el(group,'div','setting'),b=button(line,x.name,saved?'bookmark':'clock',()=>visit(x.url),'entry')
 if(x.url.startsWith('meow://'))b.classList.add('internal-link')
 el(b.lastChild,'small','',(saved?'':new Date(x.time).toLocaleString(prefs.lang==='en'?'en-US':'ru-RU')+' · ')+(displayAddress(x.url)||title(x.url)))
 if(saved)small(line,'Изменить','edit',()=>edit(data,x))
 small(line,'Удалить','x',()=>confirmAction('Удалить запись?','Запись будет удалена.','Удалить',()=>{data.splice(data.indexOf(x),1);save(saved?'marks':'history',data);star();show()}))
 }
 if(!group.children.length)el(group,'p','empty',f.value?'Совпадений нет':saved?'Здесь появятся страницы, отмеченные звёздочкой.':'История пока пуста')
 }
 f.oninput=show;show()
}
function edit(data,x){
 hide();$('heading').textContent=tr(x?'Изменить':'Добавить')+' '+tr(data===links?'ссылку':'закладку');$('label').value=x?.name||'';$('url').value=x?.url||'';$('error').textContent='';showDialog($('modal'))
 $('edit').onsubmit=e=>{e.preventDefault();let u=parse($('url').value,false),name=$('label').value.trim()
 if(!name||!u||u.startsWith('meow:')&&!routes[route(u)])return $('error').textContent=tr('Укажите название и корректный адрес')
 if(data.some(i=>i!==x&&parse(i.url,false)===u))return $('error').textContent=tr('Такой адрес уже есть')
 if(x)Object.assign(x,{url:u,name});else data.push({url:u,name});save(data===links?'links':'marks',data);dismissDialog($('modal'),draw)}
}
$('cancel').onclick=()=>dismissDialog($('modal'))
function renderLinks(){
 let box=$('links');box.replaceChildren()
 const brands={'google.com':'<b class="google">G</b>','youtube.com':'<b class="youtube">▶</b>','github.com':'<svg viewBox="0 0 24 24" fill="currentColor"><path d="M12 1a11 11 0 0 0-3.5 21.4c.55.1.75-.24.75-.53v-2.1c-3.06.67-3.7-1.3-3.7-1.3-.5-1.26-1.22-1.6-1.22-1.6-1-.68.08-.67.08-.67 1.1.08 1.68 1.14 1.68 1.14.98 1.68 2.57 1.2 3.2.92.1-.71.38-1.2.7-1.47-2.45-.28-5.02-1.22-5.02-5.44 0-1.2.43-2.18 1.14-2.95-.12-.28-.5-1.4.11-2.91 0 0 .93-.3 3.03 1.13a10.6 10.6 0 0 1 5.5 0c2.1-1.43 3.02-1.13 3.02-1.13.61 1.51.23 2.63.12 2.91.71.77 1.14 1.75 1.14 2.95 0 4.23-2.58 5.16-5.03 5.43.4.34.75 1 .75 2.04v3.05c0 .3.2.64.76.53A11 11 0 0 0 12 1"/></svg>','ru.wikipedia.org':'<b class="wiki">W</b>'}
 for(let x of links){
 let wrap=el(box,'div','quick'),b=button(wrap,'','',()=>visit(x.url));let circle=el(b,'div','circle');circle.innerHTML=brands[host(x.url)]||icon('globe');el(b,'span','',x.name);b.title=displayAddress(x.url)||title(x.url);if(x.url.startsWith('meow://'))b.classList.add('internal-link')
 function manage(e){e.preventDefault();popup(wrap,[['Изменить','edit',()=>edit(links,x)],['Удалить','x',()=>{links.splice(links.indexOf(x),1);save('links',links);renderLinks()}]])}
 small(wrap,'Управление ссылкой','more',manage);wrap.oncontextmenu=manage
 }
 if(links.length<8){let b=button(el(box,'div','quick'),'','',()=>edit(links));el(b,'div','circle').innerHTML=icon('plus');el(b,'span','','Добавить')}
}
function choose(i){choice=i;options.forEach((x,j)=>x.node.setAttribute('aria-selected',j===i));active.setAttribute('aria-activedescendant',options[i].node.id);let n=options[i].node,p=n.parentElement;if(n.offsetTop<p.scrollTop)p.scrollTop=n.offsetTop;else if(n.offsetTop+n.offsetHeight>p.scrollTop+p.clientHeight)p.scrollTop=n.offsetTop+n.offsetHeight-p.clientHeight}
function suggest(input,all=false){
 let top=input===a,v=all?'':input.value.trim(),key=v.toLowerCase(),list=top?$('matches'):$('list'),fresh=active!==input
 if(!top)t.draft=input.value
 if(!v&&!top||!prefs.suggest&&!key.startsWith('meow:')||top&&!key)return dismiss()
 if(fresh)hide();active=input;options=[];list.replaceChildren()
 function add(name,url,i,desc=''){if(!options.some(o=>o.url===url)&&options.length<(top?9:5))options.push({name,url,i,desc})}
 if(v&&!key.startsWith('meow:'))add(v,v,parse(v,false)?'globe':top?'find':'chat',top?(parse(v,false)?'Перейти':prefs.engine):'')
 if(key.startsWith('meow:')&&!options.length){let u=parse(v,false)||v;add(v,u,'about',routes[route(u)]?'meow://':'Неизвестная страница')}
 if(prefs.suggest&&key)for(let x of [...marks,...historyLog])if((x.name+' '+x.url).toLowerCase().includes(key))add(x.name,x.url,'clock',x.url)
 if(v&&!parse(v,false))for(let s of (key==='vrbo'?(prefs.lang==='en'?[' login',' owner login',' south padre island texas',' port aransas texas']:[' логин',' вход владельца',' южный остров Падре Техас',' Порт-Аранзас Техас']):(prefs.lang==='en'?[' official website',' reviews',' map',' news']:[' официальный сайт',' отзывы',' на карте',' новости'])))add(v+s,v+s,'chat')
 if(!options.length)return dismiss()
 list.hidden=false;input.setAttribute('aria-expanded','true');if(!top)$('links').hidden=true
 options.forEach((o,i)=>{let b=o.node=button(list,o.name,o.i,()=>visit(o.url),'row');if(o.url.startsWith('meow://'))b.classList.add('internal-link');if(o.desc)el(b,'small','',o.desc.startsWith('meow://')?'Внутренняя страница':o.desc);b.id='opt'+i;b.tabIndex=-1;b.setAttribute('role','option');b.onpointermove=e=>{if(e.pointerType!=='touch'&&choice!==i)choose(i)};b.onpointerdown=e=>e.preventDefault()})
 choose(0);updateOverlay()
}
for(let input of [q,a]){
 input.oninput=()=>suggest(input);input.onkeydown=e=>{
 if(e.isComposing)return
 if(e.key==='Enter'){e.preventDefault();let v=active===input&&choice>=0?options[choice].url:input.value;if(!v.trim())return;input.blur();visit(v)}
 if(['ArrowUp','ArrowDown'].includes(e.key)){e.preventDefault();if(active!==input)suggest(input);else if(choice<0)choose(e.key==='ArrowDown'?0:options.length-1);else choose((choice+(e.key==='ArrowDown'?1:-1)+options.length)%options.length)}
 }
}
q.onclick=()=>suggest(q);a.onfocus=()=>{a.select();suggest(a,true);choice=-1;options?.forEach(x=>x.node.setAttribute('aria-selected','false'));a.removeAttribute('aria-activedescendant')}
a.onblur=()=>{a.value=displayAddress(current())}
// Alt+Enter в строке поиска или адреса открывает результат в новой вкладке.
for(const input of [a,q])input.addEventListener('keydown',e=>{
 if(e.key!=='Enter'||!e.altKey||e.ctrlKey||e.metaKey||!input.value.trim())return
 e.preventDefault();e.stopImmediatePropagation()
 const value=input===q&&choice>=0&&options?.[choice]?options[choice].url:input.value;dismiss();create();visit(value)
},true)
$('search').onsubmit=e=>{e.preventDefault();const value=active===q&&choice>=0?options[choice].url:q.value;if(value.trim())visit(value)}
$('extra').onclick=()=>popup($('extra'),Object.keys(engines).map(e=>[e,e===prefs.engine?'check':'find',()=>{prefs.engine=e;save('prefs',prefs);apply();q.focus();notify(tr('Поиск ·')+' '+e)}]),true)
$('add').onclick=()=>create();$('red').onclick=()=>{hide();if(desktop?.window)desktop.window('close');else window.close()}
$('green').onclick=()=>{$('green').title=tr($('frame').classList.toggle('full')?'Восстановить размер':'Развернуть окно')}
$('yellow').onclick=()=>{$('frame').hidden=true;$('restore').hidden=false}
$('restore').onclick=()=>{$('frame').hidden=false;$('restore').hidden=true}
$('home').onclick=()=>visit(home);$('book').onclick=()=>visit('meow://bookmarks')
function closeDownloadsPop(){const pop=$('downloads-pop');if(!pop.hidden)pop.hidden=true;$('downloads').setAttribute('aria-expanded','false')}
function openDownloadsPop(count){
 const pop=$('downloads-pop'),list=$('downloads-pop-list');list.textContent=''
 const card=el(list,'div','downloads-pop-card')
 const icon=el(card,'div','download-pop-icon');icon.innerHTML='<svg viewBox="0 0 24 24"><path d="M12 4v11m-5-5 5 5 5-5M5 20h14"/></svg>'
 const copy=el(card,'div','download-pop-copy')
 el(copy,'div','download-pop-name',count===1?'Загрузка файла':'Загрузки · '+count)
 el(copy,'div','download-pop-status','Идёт скачивание')
 const open=el(card,'button','download-pop-open','');open.title=tr('Загрузки');open.setAttribute('aria-label',tr('Загрузки'));open.innerHTML='<svg viewBox="0 0 24 24"><path d="M9 6l6 6-6 6"/></svg>';open.onclick=()=>{closeDownloadsPop();visit('meow://downloads')}
 pop.hidden=false;$('downloads').setAttribute('aria-expanded','true');clearTimeout(downloadsPopTimer);downloadsPopTimer=setTimeout(closeDownloadsPop,5000)
}
$('downloads').onclick=e=>{
 e.stopPropagation()
 if(!$('downloads-pop').hidden){closeDownloadsPop();visit('meow://downloads');return}
 openDownloadsPop(Math.max(1,Number(downloadsItems.length||0)))
}
$('side').onclick=()=>popup($('side'),['bookmarks','history','settings'].map(k=>[...routes[k],()=>visit('meow://'+k)]),true)
$('more').onclick=()=>popup($('more'),[
 ['heading','Быстрые действия'],
 ['Новая вкладка','plus',()=>create()],
 ['Вернуть закрытую','reload',closed.length?reopen:null],
 ['Размер окна','panel',()=>$('green').click()],
 [],
 ['heading','Библиотека'],
 ['История','clock',()=>visit('meow://history')],
 ['Закладки','bookmark',()=>visit('meow://bookmarks')],
 [],
 ['heading','Настройки'],
 ['Основные','sliders',()=>visit('meow://settings')],
 ['Внешний вид','theme',()=>visit('meow://settings/appearance')],
 ['Поисковая система','find',()=>visit('meow://settings/search')],
 ['Движок страниц','globe',()=>visit('meow://settings/engine')],
 ['Конфиденциальность','shield',()=>visit('meow://settings/privacy')],
 [],
 ['О Meow','about',()=>visit('meow://about')]
])
$('back').onclick=()=>{if(t.pos>0){t.pos--;draw()}};$('forward').onclick=()=>{if(t.pos<t.entries.length-1){t.pos++;draw()}}
$('reload').onclick=()=>{if(desktop&&(enginePage(current())||prefs.renderer==='catengine'&&catEnginePage(current())))desktop.reload();else if(host(current()))openExternal(current());else draw()}
$('fav').onclick=()=>{let url=current(),i=marks.findIndex(m=>m.url===url);if(i<0)marks.unshift({name:title(url),url});else marks.splice(i,1);save('marks',marks);star();notify(i<0?'Закладка добавлена':'Закладка удалена');if(url==='meow://bookmarks')draw()}
$('copy').onclick=async()=>{try{await navigator.clipboard.writeText(current());notify('Адрес скопирован')}catch{a.focus();a.select();notify('Нажмите Ctrl+C')}}
$('info').onclick=()=>notify(t?.compatibilityMode?tr('YouTube работает в режиме совместимости WebView'):host(current())?tr('Внешняя страница ·')+' '+host(current()):tr('Локальная страница Meow'))
$('tablist').onclick=()=>popup($('tablist'),tabs.map(x=>[title(x.entries[x.pos]),x===t?'check':'panel',()=>switchTab(x)]).concat([[],['Вернуть закрытую','reload',closed.length?reopen:null]]))
document.onpointerdown=e=>{if(!e.target.closest('#downloads-wrap'))closeDownloadsPop();if(!pageContextMenu.hidden&&!pageContextMenu.contains(e.target))hidePageContext();if(!menu.hidden&&menu.anchor?.contains(e.target))return;if(!e.target.closest('#menu,#matches,#box,#addr')&&!menu.anchor?.contains(e.target))hide();if((e.target===q||e.target===a)&&!menu.hidden)hide()}
$('tabs').addEventListener('wheel',e=>{
 const bar=e.currentTarget
 if(bar.scrollWidth>bar.clientWidth&&Math.abs(e.deltaY)>Math.abs(e.deltaX)){e.preventDefault();bar.scrollLeft+=e.deltaY}
},{passive:false})
window.addEventListener('resize',hide)
window.addEventListener('pagehide',persist);document.onkeydown=e=>{if($('modal').open||$('confirmation').open)return;if((e.ctrlKey||e.metaKey)&&e.key.toLowerCase()==='f'){e.preventDefault();e.stopPropagation();showFindBar();return}if(e.key==='Escape'&&!pageContextMenu.hidden){e.preventDefault();hidePageContext();return}if(e.key==='Escape'&&!$('findbar').hidden){$('findbar').hidden=true;return}if(e.key==='Escape'){const anchor=menu.anchor;hide();if(anchor)anchor.focus();else if(document.activeElement===a)a.blur()}if(e.altKey&&e.key.toLowerCase()==='d'){e.preventDefault();a.focus();a.select()}if(e.altKey&&e.key.toLowerCase()==='n'){e.preventDefault();create()}}
menu.onkeydown=e=>{
 const items=[...menu.querySelectorAll('button:not(:disabled)')],index=items.indexOf(document.activeElement)
 if(!items.length||!['ArrowUp','ArrowDown','Home','End'].includes(e.key))return
 e.preventDefault();const next=e.key==='Home'?0:e.key==='End'?items.length-1:(index+(e.key==='ArrowUp'?-1:1)+items.length)%items.length;items[next].focus()
}
document.onfocusin=e=>{if(active&&e.target!==active&&!e.target.closest('#box,#matches'))dismiss()}
window.addEventListener('meow-settings',apply)
// Перетаскиваемый питомец: берётся только за самого кота (по непрозрачным пикселям),
// остальная область картинки не перехватывает клики. Позиция хранится в долях окна.
{
 const pet=$('furry-pet'),root=document.documentElement;let drag=null,overlayFrame=0,swallowClick=false
 pet.addEventListener('load',()=>{petMask=null;positionFurryPet();updateOverlay()})
 const clamp=(value,min,max)=>Math.max(min,Math.min(max,value))
 const stop=()=>{
  if(!drag)return
  drag=null;root.classList.remove('pet-drag');save('prefs',prefs);updateOverlay()
  setTimeout(()=>{swallowClick=false},60)
 }
 window.addEventListener('pointerdown',e=>{
  if(e.button!==0||pet.hidden||!petHit(e.clientX,e.clientY))return
  const r=pet.getBoundingClientRect(),frame=$('frame').getBoundingClientRect()
  drag={id:e.pointerId,x:e.clientX,y:e.clientY,left:r.left-frame.left,top:r.top-frame.top};swallowClick=true
  root.classList.add('pet-drag');e.preventDefault();e.stopPropagation()
 },true)
 window.addEventListener('pointermove',e=>{
  if(!drag){root.classList.toggle('pet-hover',!pet.hidden&&e.buttons===0&&petHit(e.clientX,e.clientY));return}
  if(drag.id!==e.pointerId)return
  const frame=$('frame').getBoundingClientRect(),maxX=Math.max(0,frame.width-pet.offsetWidth),maxY=Math.max(0,frame.height-pet.offsetHeight)
  const left=clamp(drag.left+e.clientX-drag.x,0,maxX),top=clamp(drag.top+e.clientY-drag.y,0,maxY)
  pet.style.left=left+'px';pet.style.top=top+'px'
  prefs.petPosition={x:maxX?left/maxX:0,y:maxY?top/maxY:0}
  if(!overlayFrame)overlayFrame=requestAnimationFrame(()=>{overlayFrame=0;updateOverlay()})
 },true)
 window.addEventListener('pointerup',e=>{if(drag?.id===e.pointerId)stop()},true)
 window.addEventListener('pointercancel',e=>{if(drag?.id===e.pointerId)stop()},true)
 window.addEventListener('blur',stop)
 window.addEventListener('click',e=>{if(swallowClick){e.preventDefault();e.stopPropagation()}},true)
 window.addEventListener('resize',()=>{positionFurryPet();updateOverlay()})
}
// Desktop host: native pages stay outside the trusted HTML renderer.
const identities=new WeakMap()
let serial=0
function tabId(obj){if(!identities.has(obj))identities.set(obj,++serial);return identities.get(obj)}
let currentEpoch=0
let surface=null,engineMovement=null,engineMoveScheduled=false,engineKeyboard=null
function ensureSurface(){
 if(surface)return !!surface.gl
 surface=new MeowSurface()
 if(!surface.gl)return false
 surface.node.style.opacity='0'
 surface.node.setAttribute('aria-label',tr('CatEngine page'))
 return true
}
function showCatEnginePage(){
 if(!ensureSurface()){
  page.replaceChildren()
  const box=el(page,'div','message');el(box,'h1','','CatEngine')
  el(box,'p','','WebGL 2 is unavailable. CatEngine cannot display this page.')
  return
 }
 page.replaceChildren(surface.node)
 if(engineKeyboard)page.appendChild(engineKeyboard)
 surface.node.style.opacity='0'
 attachSurfaceInput()
}
function measureNativeView(){
 if(!desktop||page.hidden)return
 const r=page.getBoundingClientRect()
 if(r.width>0&&r.height>0)desktop.viewport(r.x,r.y,r.width,r.height)
}
function currentFor(tab){return tab.entries[tab.pos]}
function engineEvent(e,kind,extra={}){
 const rect=surface.node.getBoundingClientRect()
 const x=Number.isFinite(e.clientX)?(e.clientX-rect.left)*surface.node.width/Math.max(1,rect.width):0
 const y=Number.isFinite(e.clientY)?(e.clientY-rect.top)*surface.node.height/Math.max(1,rect.height):0
 return {epoch:currentEpoch,kind,x,y,ctrl:!!e.ctrlKey,shift:!!e.shiftKey,alt:!!e.altKey,...extra}
}
function closeEngineMedia(){if(engineMediaDialog?.open)dismissDialog(engineMediaDialog)}
function mediaDialog(video,onClose=()=>{}){
 closeEngineMedia()
 const dialog=document.createElement('dialog');dialog.className='engine-media-dialog'
 const player=document.createElement(video?'video':'audio')
 player.controls=true;player.preload='metadata';player.setAttribute('referrerpolicy','no-referrer')
 const footer=document.createElement('footer'),close=document.createElement('button');close.textContent=tr('Закрыть')
 close.onclick=()=>dismissDialog(dialog);footer.appendChild(close);dialog.append(player,footer);document.body.appendChild(dialog)
 dialog.addEventListener('cancel',e=>{e.preventDefault();dismissDialog(dialog)})
 dialog.addEventListener('close',()=>{player.pause();player.removeAttribute('src');player.load();onClose();dialog.remove();if(engineMediaDialog===dialog)engineMediaDialog=null})
 engineMediaDialog=dialog;showDialog(dialog);return {dialog,player}
}
function playEngineMedia(url,video){
 let source;try{source=new URL(url)}catch{return}
 if(!['https:','http:'].includes(source.protocol)||source.username||source.password)return
 const {player}=mediaDialog(video);player.src=source.href;player.play().catch(()=>{})
}
function playEngineStream(msg){
 if(typeof MediaSource!=='function')return
 const source=new MediaSource(),url=URL.createObjectURL(source),tracks=new Map()
 const stream={id:msg.source,epoch:msg.epoch,source,tracks,ended:false,closed:false}
 const {player,dialog}=mediaDialog(msg.video===true,()=>{
  stream.closed=true;URL.revokeObjectURL(url)
  if(engineMediaStream===stream){engineMediaStream=null;desktop.input({epoch:stream.epoch,kind:'media-close'})}
 })
 engineMediaStream=stream;stream.player=player;stream.dialog=dialog
 source.addEventListener('sourceopen',()=>pumpMediaStream(stream));player.src=url;player.play().catch(()=>{})
}
function mediaStreamError(stream,error){
 if(stream.closed)return
 let message=stream.dialog.querySelector('.engine-media-error')
 if(!message){message=document.createElement('p');message.className='engine-media-error';stream.dialog.prepend(message)}
 message.textContent=String(error?.message||error||'Media decoding error')
}
function pumpMediaStream(stream){
 if(stream.closed||stream.source.readyState!=='open')return
 try{
  for(const track of stream.tracks.values()){
   if(!track.buffer){
    if(!MediaSource.isTypeSupported(track.mime))throw Error('Unsupported media format: '+track.mime)
    track.buffer=stream.source.addSourceBuffer(track.mime)
    track.buffer.addEventListener('updateend',()=>pumpMediaStream(stream))
    track.buffer.addEventListener('error',()=>mediaStreamError(stream,'Media decoder rejected a fragment'))
   }
   if(!track.buffer.updating&&track.queue.length)track.buffer.appendBuffer(track.queue.shift())
  }
  if(stream.ended&&stream.tracks.size&&[...stream.tracks.values()].every(track=>track.buffer&&!track.buffer.updating&&!track.queue.length))stream.source.endOfStream()
 }catch(error){mediaStreamError(stream,error)}
}
function appendEngineStream(msg){
 const stream=engineMediaStream
 if(!stream||stream.closed||stream.id!==msg.source||stream.epoch!==msg.epoch)return
 if(msg.type==='media_stream_end'){stream.ended=true;pumpMediaStream(stream);return}
 if(typeof msg.data!=='string'||msg.data.length>350000||typeof msg.mime!=='string')return
 let track=stream.tracks.get(msg.track)
 if(!track){if(stream.tracks.size>=4)return;track={mime:msg.mime,queue:[],buffer:null};stream.tracks.set(msg.track,track)}
 try{track.queue.push(Uint8Array.from(atob(msg.data),c=>c.charCodeAt(0)));pumpMediaStream(stream)}catch(error){mediaStreamError(stream,error)}
}
function handleEngineMessage(msg){
 if(msg.type==='media_stream_begin'&&msg.epoch===currentEpoch&&msg.id===tabId(t)){playEngineStream(msg);return}
 if((msg.type==='media_stream_chunk'||msg.type==='media_stream_end')&&msg.epoch===currentEpoch&&msg.id===tabId(t)){appendEngineStream(msg);return}
 if(msg.type==='media'&&msg.epoch===currentEpoch&&msg.id===tabId(t)&&typeof msg.url==='string'){playEngineMedia(msg.url,msg.video===true);return}
 if(msg.type==='clipboard'&&msg.epoch===currentEpoch&&typeof msg.text==='string'){navigator.clipboard.writeText(msg.text).catch(()=>{});return}
 if(msg.type==='loading'){
  const tab=tabs.find(x=>tabId(x)===msg.id)
  if(tab){tab.loading=true;renderTabs()}
  return
 }
 if(msg.type==='frame'){
  const visible=surface&&msg.epoch===currentEpoch&&msg.id===tabId(t)&&t.renderMode==='catengine'&&catEnginePage(current())
  if(!surface||!surface.gl)return
  try{surface.frame(msg,visible)}catch(error){
   if(visible){page.replaceChildren();const box=el(page,'div','message');el(box,'h1','','CatEngine');el(box,'p','',String(error))}
   return
  }
  if(visible){
   const url=typeof msg.url==='string'?msg.url:current()
   if(typeof msg.title==='string'&&msg.title){t.titleURL=url;t.pageTitle=msg.title.slice(0,256)}
   if(msg.error){
    page.replaceChildren();const box=el(page,'div','message');el(box,'h1','','Could not open page');el(box,'p','',msg.error)
    button(box,'Try again','reload',()=>desktop.reload(),'primary')
   }else{
    if(!surface.node.isConnected){page.replaceChildren(surface.node);if(engineKeyboard)page.appendChild(engineKeyboard)}
    surface.node.style.opacity='1'
   }
   if(msg.loading===false){t.loading=false;renderTabs()}
   document.title=(t.pageTitle||title(url))+' · Meow'
  }
  return
 }
 if(msg.type==='address'){
  const tab=tabs.find(x=>tabId(x)===msg.id)
  if(!tab||msg.epoch!==currentEpoch||typeof msg.url!=='string')return
  if(msg.replace)tab.entries[tab.pos]=msg.url
  else tab.entries.splice(++tab.pos,Infinity,msg.url)
  tab.titleURL=msg.url;persist();renderTabs()
  if(tab===t){a.value=displayAddress(msg.url);updatePageIndicator(msg.url);document.title=title(msg.url)+' · Meow';$('back').disabled=!tab.pos;$('forward').disabled=tab.pos===tab.entries.length-1}
  return
 }
 if(msg.type==='navigate'){
  if(msg.epoch!==currentEpoch||typeof msg.url!=='string')return
  if(msg.newTab)create(msg.url);else visit(msg.url)
 }
 if(msg.type==='js_navigation'){
  if(msg.epoch!==currentEpoch||msg.id!==tabId(t)||typeof msg.url!=='string')return
  if(msg.kind==='reload'){desktop.reload();return}
  if(msg.kind==='visit'){visit(msg.url);return}
  if(msg.kind==='replace'){
   t.entries[t.pos]=msg.url;t.draft='';draw();return
  }
  if(msg.kind==='push_state'){
   t.entries.splice(++t.pos,Infinity,msg.url);t.engineHistory='push_state';t.draft='';draw();return
  }
  if(msg.kind==='replace_state'){
   t.entries[t.pos]=msg.url;t.engineHistory='replace_state';t.draft='';draw()
  }
 }
}
if(desktop){
 desktop.listen(handleEngineMessage)
 new ResizeObserver(measureNativeView).observe(page)
}
function attachSurfaceInput(){
 if(!surface||surface.node.dataset.inputReady)return
 const node=surface.node
 node.dataset.inputReady='true'
 const keyboard=document.createElement('textarea')
 keyboard.className='engine-keyboard';keyboard.tabIndex=-1;keyboard.setAttribute('aria-label',tr('CatEngine page'))
 keyboard.autocomplete='off';keyboard.spellcheck=false;keyboard.setAttribute('autocorrect','off')
 engineKeyboard=keyboard;page.appendChild(keyboard)
 let composing=false
 const sendText=()=>{
  if(composing||!keyboard.value)return
  const text=keyboard.value;keyboard.value=''
  const chars=Array.from(text)
  for(let start=0;start<chars.length;start+=512)desktop.input(engineEvent({},'text',{text:chars.slice(start,start+512).join('')}))
 }
 keyboard.addEventListener('compositionstart',()=>{composing=true})
 keyboard.addEventListener('compositionend',()=>{composing=false;queueMicrotask(sendText)})
 keyboard.addEventListener('input',e=>{if(!e.isComposing)sendText()})
 keyboard.addEventListener('paste',e=>{
  const text=e.clipboardData?.getData('text/plain')
  if(text!==undefined){e.preventDefault();keyboard.value=text;sendText()}
 })
 node.addEventListener('pointermove',e=>{
  engineMovement=engineEvent(e,'move')
  if(!engineMoveScheduled){engineMoveScheduled=true;requestAnimationFrame(()=>{engineMoveScheduled=false;if(engineMovement){desktop.input(engineMovement);engineMovement=null}})}
 })
 node.addEventListener('pointerdown',e=>{keyboard.focus({preventScroll:true});node.setPointerCapture(e.pointerId);desktop.input(engineEvent(e,'button',{button:e.button,down:true}))})
 node.addEventListener('pointerup',e=>desktop.input(engineEvent(e,'button',{button:e.button,down:false})))
 node.addEventListener('pointercancel',e=>desktop.input(engineEvent(e,'button',{button:e.button,down:false})))
 node.addEventListener('pointerleave',e=>desktop.input(engineEvent(e,'leave')))
 node.addEventListener('contextmenu',e=>e.preventDefault())
 node.addEventListener('wheel',e=>{e.preventDefault();const scale=e.deltaMode===1?32:e.deltaMode===2?node.height:1;desktop.input(engineEvent(e,'wheel',{delta_x:-e.deltaX*scale,delta_y:-e.deltaY*scale}))},{passive:false})
 const keyName=e=>((e.ctrlKey||e.metaKey)&&/^Key[A-Z]$/.test(e.code))?e.code.slice(3):e.key
 const handleKey=e=>{
  if(e.isComposing||composing)return
  const shortcut=(e.ctrlKey||e.metaKey)&&!e.getModifierState('AltGraph')
  if(shortcut&&keyName(e).toLowerCase()==='v')return
  if(!shortcut&&(!e.altKey||e.getModifierState('AltGraph'))&&Array.from(e.key).length===1)return
  if(['Shift','Control','Alt','Meta','AltGraph'].includes(e.key))return
  e.preventDefault()
  desktop.input(engineEvent(e,'key',{key:keyName(e),down:true,repeat:e.repeat}))
 }
 keyboard.addEventListener('keydown',handleKey)
 keyboard.addEventListener('keyup',e=>{if(!e.isComposing)desktop.input(engineEvent(e,'key',{key:keyName(e),down:false}))})
 // A keyboard-focused canvas (e.g. Tab navigation) forwards focus to the
 // browser's text input bridge so IME and clipboard events are available.
 node.addEventListener('focus',()=>keyboard.focus({preventScroll:true}))

}
window.meowState=state=>{
 if(state.note)notify(state.note)
 const downloadsCount=Number(state.dlCount||0)
 const downloadsButton=$('downloads'),badge=$('downloads-badge')
 downloadsButton.classList.toggle('active',downloadsCount>0)
 badge.hidden=downloadsCount<=0
 badge.textContent=downloadsCount>9?'9+':String(downloadsCount)
 downloadsButton.title=downloadsCount>0?tr('Загрузки')+' · '+downloadsCount:tr('Загрузки')
 downloadsButton.setAttribute('aria-label',downloadsButton.title)
 if(downloadsCount>0&&!downloadsWasActive){openDownloadsPop(downloadsCount)}
 else if(downloadsCount===0&&downloadsWasActive){setTimeout(closeDownloadsPop,900)}
 downloadsWasActive=downloadsCount>0
 const byId=new Map((state.tabs||[]).filter(x=>Number.isSafeInteger(x.uiId)).map(x=>[x.uiId,x]))
 for(const tab of tabs){
  const native=byId.get(tabId(tab))
  if(!native)continue
  const url=currentFor(tab)
  tab.loading=!!native.loading
  if(host(url)&&host(native.url)&&native.url!==url){
   tab.entries.splice(++tab.pos,Infinity,native.url)
   tab.titleURL=native.url
   tab.pageTitle=native.title||''
  }else if(host(url)&&native.url===url){
   tab.titleURL=url
   tab.pageTitle=native.title||''
  }
 }
 if(t){
  const native=byId.get(tabId(t))
  if(native&&host(current())){
   a.value=native.url
   updatePageIndicator(native.url)
   document.title=(native.title||title(native.url))+' · Meow'
   $('back').disabled=!t.pos
   $('forward').disabled=t.pos===t.entries.length-1
  }
 }
 if(typeof state.maximized==='boolean')$('frame').classList.toggle('full',state.maximized)
 renderTabs()
 requestAnimationFrame(measureNativeView)
}
let findQuery=''
function showFindBar(initial=''){
 const bar=$('findbar');bar.hidden=false
 const input=$('find-input');input.value=initial||findQuery||'';input.focus();input.select()
 if(initial)runPageFind(true)
}
function runPageFind(forward=true){
 const query=$('find-input').value;findQuery=query
 $('find-count').textContent=query?'…':''
 if(desktop?.find)desktop.find(query,forward)
 else if(query)window.find(query,false,false,forward,false,false,false,false)
}
$('find-input').oninput=()=>runPageFind(true)
$('find-input').onkeydown=e=>{if(e.key==='Enter')runPageFind(!e.shiftKey)}
$('find-prev').onclick=()=>runPageFind(false)
$('find-next').onclick=()=>runPageFind(true)
$('find-close').onclick=()=>{$('findbar').hidden=true;$('find-input').blur()}
window.meowBrowserCommand=command=>{
 if(command==='dismiss'){sentOverlay='';hide();hidePageContext()}
 else if(command==='find')showFindBar()
 else if(command==='new')create()
 else if(command==='close')remove(t)
 else if(command==='reload')$('reload').click()
 else if(command==='back')$('back').click()
 else if(command==='forward')$('forward').click()
 else if(command==='reopen')reopen()
 else if(command==='bookmark')$('fav').click()
 else if(command==='home')visit(home)
 else if(command==='history'||command==='bookmarks'||command==='settings'||command==='downloads')visit('meow://'+command)
 else if(command==='duplicate'){if(t)create(current())}
 else if(/^tab:[1-9]$/.test(command)){const n=+command[4];switchTab(n===9?tabs[tabs.length-1]:tabs[n-1]||t)}
 else if(command==='address'){a.focus();a.select()}
 else if(command==='next'||command==='previous')switchTab(tabs[(tabs.indexOf(t)+(command==='next'?1:-1)+tabs.length)%tabs.length])
}
window.meowPageContext=details=>openPageContext(details)
window.meowOpenUrl=url=>create(url)
if(desktop){
 new ResizeObserver(measureNativeView).observe(page)
 $('red').onclick=()=>desktop.window('close')
 $('green').onclick=()=>desktop.window('max')
 $('yellow').onclick=()=>desktop.window('min')
 $('tabs').onmousedown=e=>{if(e.button===0&&!e.target.closest('.tab,button'))nativeSend({cmd:'win',v:'drag'})}
}
const startUrl=preview?home:window.meowStartUrl||home
const session=!preview&&prefs.restore&&read('session',null)
if(!preview){try{localStorage.removeItem('meow.miwModel')}catch{}}
if(session?.tabs?.length){
 for(const tab of session.tabs)tab.entries=tab.entries.map(url=>/^meow:\/\/(?:miw|settings\/miw)(?:[/?#]|$)/i.test(url)?home:url)
 tabs.push(...session.tabs);t=tabs[session.index]||tabs[0];draw()
}else create(startUrl)
if(desktop){
 if(desktop.updateComplete&&read('seenUpdateVersion','')!==desktop.version){
  create('meow://update',{...fresh('meow://update'),releaseNotice:true});save('seenUpdateVersion',desktop.version)
 }
 if(desktop.updateFailed)notify('Не удалось обновить браузер. Предыдущая версия восстановлена.',10000)
 if(desktop.updateSupported){
  nativeSend({cmd:'update-check',silent:true})
  setInterval(()=>{if(['idle','up-to-date','error'].includes(updatePhase))nativeSend({cmd:'update-check',silent:true})},60*60*1000)
 }
 syncTheme()
 nativeSend({cmd:'ready'})
}
