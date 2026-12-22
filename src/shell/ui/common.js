(()=>{
const dict={
 en:{
  newTab:'New tab (Ctrl+T)',newTabShort:'New tab',back:'Back (Alt+←)',forward:'Forward (Alt+→)',
  reload:'Reload (Ctrl+R)',stop:'Stop',home:'Home',search:'Search or address',
  downloads:'Downloads (Ctrl+J)',downloadsTitle:'Downloads',menu:'Menu',
  history:'History',historyTitle:'History',settings:'Settings',settingsTitle:'Settings',engine:'Engine check',
  bookmarks:'Bookmarks',bookmarksTitle:'Bookmarks',closeTab:'Close tab',loadingTab:'Loading…',
  loading:'Loading',bookmarkAdded:'Bookmark added',bookmarkRemoved:'Bookmark removed',
  clearList:'Clear list',clearHistory:'Clear history',historyCleared:'History cleared',emptyDownloads:'Nothing downloaded yet',
  emptyHistory:'No history yet',emptyBookmarks:'No bookmarks yet',running:'Downloading…',
  done:'Done',failed:'Failed',open:'Open',showFolder:'Show in folder',remove:'Remove',
  downloadStarted:'Downloading {0}',downloaded:'Downloaded {0}',downloadFailed:'Could not download {0}',
  addBookmark:'Add bookmark',addCurrentBookmark:'Add current page',bookmarkCurrentPage:'Current page: {0}',bookmarkOpenPage:'Open a regular webpage in another tab, then return here.',pageUnresponsiveTitle:'This page stopped responding',pageIsolated:'Meow replaced the unresponsive page view. Other tabs and the browser menu should remain available.',pageRestoreInstruction:'You can retry loading the original address or close this tab.',retryPage:'Retry loading',closeCurrentTab:'Close tab',theme:'Theme',appearance:'Appearance',language:'Language',
  searchEngine:'Search engine',light:'Light',dark:'Dark',english:'English',russian:'Русский',
  google:'Google',duckduckgo:'DuckDuckGo',version:'Version',autoSaved:'Changes are saved automatically',
  visited:'Visited',noTitle:'Untitled',
  minimize:'Minimize',maximize:'Maximize',restore:'Restore',closeWindow:'Close',
  importTitle:'Import bookmarks',importChrome:'From Chrome',importBrave:'From Brave',importFirefox:'From Firefox',
  imported:'Imported {0} bookmarks',importNone:'No bookmarks found',importFailed:'Import failed',
  pageTimeout:'Page load timed out',pageUnresponsive:'This page stopped responding',pageRecovered:'Page view restored',addressBlocked:'Address blocked',openedExternally:'Opened in another app',
  sessionsSaved:'Website sessions and logins are saved in the browser profile',
  searchDownloads:'Search downloads',clearFinished:'Clear finished',allDownloads:'All',
  runningDownloads:'Running',finishedDownloads:'Finished',failedDownloads:'Failed',
  totalDownloads:'Total downloads',noDownloadMatches:'No matching downloads'
 },
 ru:{
  newTab:'Новая вкладка (Ctrl+T)',newTabShort:'Новая вкладка',back:'Назад (Alt+←)',
  forward:'Вперёд (Alt+→)',reload:'Обновить (Ctrl+R)',stop:'Остановить',home:'Домой',
  search:'Поиск или адрес',downloads:'Загрузки (Ctrl+J)',downloadsTitle:'Загрузки',menu:'Меню',
  history:'История',historyTitle:'История',settings:'Настройки',settingsTitle:'Настройки',engine:'Проверка движка',
  bookmarks:'Закладки',bookmarksTitle:'Закладки',closeTab:'Закрыть вкладку',loadingTab:'Загрузка…',
  loading:'Загрузка',bookmarkAdded:'Закладка добавлена',bookmarkRemoved:'Закладка удалена',
  clearList:'Очистить список',clearHistory:'Очистить историю',historyCleared:'История очищена',emptyDownloads:'Пока ничего не скачано',
  emptyHistory:'История пуста',emptyBookmarks:'Закладок пока нет',running:'Скачивается…',
  done:'Готово',failed:'Ошибка',open:'Открыть',showFolder:'В папке',remove:'Убрать',
  downloadStarted:'Скачивание: {0}',downloaded:'Скачано: {0}',downloadFailed:'Не удалось скачать: {0}',
  addBookmark:'В закладки',addCurrentBookmark:'Добавить текущую страницу',bookmarkCurrentPage:'Текущая страница: {0}',bookmarkOpenPage:'Откройте обычный сайт в другой вкладке, затем вернитесь сюда.',pageUnresponsiveTitle:'Эта страница перестала отвечать',pageIsolated:'Meow заменил зависшую страницу экраном восстановления. Остальные вкладки и меню должны оставаться доступными.',pageRestoreInstruction:'Можно повторить загрузку исходного адреса или закрыть эту вкладку.',retryPage:'Повторить загрузку',closeCurrentTab:'Закрыть вкладку',theme:'Тема',appearance:'Внешний вид',language:'Язык',
  searchEngine:'Поисковик',light:'Светлая',dark:'Тёмная',english:'English',russian:'Русский',
  google:'Google',duckduckgo:'DuckDuckGo',version:'Версия',autoSaved:'Изменения сохраняются автоматически',
  visited:'Посещено',noTitle:'Без названия',
  minimize:'Свернуть',maximize:'Развернуть',restore:'Восстановить',closeWindow:'Закрыть',
  importTitle:'Импорт закладок',importChrome:'Из Chrome',importBrave:'Из Brave',importFirefox:'Из Firefox',
  imported:'Импортировано закладок: {0}',importNone:'Закладки не найдены',importFailed:'Не удалось импортировать',
  pageTimeout:'Истекло время ожидания загрузки страницы',pageUnresponsive:'Страница перестала отвечать',pageRecovered:'Вкладка восстановлена',addressBlocked:'Адрес заблокирован',openedExternally:'Открыто в другом приложении',
  sessionsSaved:'Сессии и входы на сайтах сохраняются в профиле браузера',
  searchDownloads:'Поиск загрузок',clearFinished:'Очистить завершённые',allDownloads:'Все',
  runningDownloads:'Идут',finishedDownloads:'Завершённые',failedDownloads:'С ошибкой',
  totalDownloads:'Всего загрузок',noDownloadMatches:'Загрузки не найдены'
 }
};
const initial=window.meowSettings||{theme:'light',lang:'en',engine:'google',version:'0.16.1'};
window.M=(key,...args)=>{
 const table=dict[(window.meowSettings||initial).lang]||dict.en;
 let s=table[key]??dict.en[key]??key;
 args.forEach((v,i)=>{s=s.split('{'+i+'}').join(String(v))});
 return s;
};
window.meowApplySettings=next=>{
 window.meowSettings=Object.assign({},initial,window.meowSettings||{},next||{});
 const root=document.documentElement;
 if(root){root.dataset.theme=window.meowSettings.theme;root.dataset.lang=window.meowSettings.lang}
 const apply=()=>{
  document.querySelectorAll('[data-i18n]').forEach(n=>{n.textContent=M(n.dataset.i18n)});
  document.querySelectorAll('[data-i18n-title]').forEach(n=>{n.title=M(n.dataset.i18nTitle)});
  document.querySelectorAll('[data-i18n-ph]').forEach(n=>{n.placeholder=M(n.dataset.i18nPh)});
 };
 apply();
 window.dispatchEvent(new CustomEvent('meow-settings',{detail:window.meowSettings}));
};
window.meowTranslate=()=>window.meowApplySettings(window.meowSettings||initial);
const boot=()=>window.meowApplySettings(initial);
if(document.readyState==='loading')document.addEventListener('DOMContentLoaded',boot,{once:true});else boot();
})();
