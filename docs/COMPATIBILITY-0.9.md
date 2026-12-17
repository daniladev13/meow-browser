# MeowBrowser 0.9.0 — HTML compatibility foundation

## В этой версии
- HTML: неявный documentElement/html/head/body; нормализация CRLF и NUL;
  закрытие распространённых необязательных тегов, включая p, li, option и
  группы таблиц; неявные tbody/tr для обычных таблиц; raw text/RCDATA.
- HTML: стандартная таблица именованных HTML5-ссылок (2231 ключ, включая
  legacy-варианты без точки с запятой); числовые ссылки, Unicode replacement,
  Windows-1252 remapping, различия text/attribute context.
- CSS: :root, :link/:any-link, :empty, :disabled, :checked;
  атрибуты и операторы =, ~=, |=, ^=, $=, *=; quoted attribute values
  в descendant/child selectors. CSS custom properties наследуются с
  ограниченным var() и fallback; значения и имена custom properties
  не переводятся в нижний регистр до вычисления.
- Ресурсы и скрипты в template остаются инертными при начальном обходе.
- Electron shell без использования Chromium для внешних сайтов.
- QuickJS остаётся в отдельном worker; внешний JS по-прежнему отключён.

## Проверка
Один целевой интеграционный тест
`render::layout::compatibility_09_document_and_styles` прошёл в Linux.
Он проверяет дерево, таблицы, сущности, инертный template и CSS в
построенном layout. Другие тесты не прогонялись по запросу пользователя.
Windows x64 cross build: собраны MeowEngine.exe и MeowJsWorker.exe.
Реальный запуск на Windows и сравнение произвольных сайтов не проверены.

## Ограничения и следующий этап
Это частичная реализация HTML5, не полная WHATWG-conformance: остаются
adoption agency, полноценные insertion modes, foster parenting и SVG.
CSS: нет полной поддержки @media, @supports, @layer, сложных псевдоклассов,
flex/grid размеров и позиционирования. Современные JS-сайты останутся
неполными до Web API/DOM и безопасного запуска внешних скриптов.
0.10: расширять CSS cascade/selector matching, responsive layout,
длины и box model; дальше полноценный Flexbox/Grid, затем DOM/Web APIs.

## Данные
named_entities.rs сгенерирован из таблицы Python stdlib html.entities.html5
(данные именованных символьных ссылок HTML5). Код декодера написан на Rust.
