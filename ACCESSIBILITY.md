# Доступность / Accessibility

## Обязательства / Commitment

DimaSter — терминал, поэтому доступность — это читаемость и управляемость с клавиатуры.
DimaSter is a terminal, so accessibility means legibility and full keyboard control.

## Что есть / What is supported

- Всё управление с клавиатуры; клавиши меняются в Lua (`keys`, меню «Изменение биндов»). / Full keyboard control, rebindable in Lua.
- Размер, начертание и семейство шрифта, межстрочный интервал и цвета настраиваются; 800+ тем, в том числе с высокой контрастностью. / Configurable fonts, spacing and colors; 800+ themes, including high-contrast ones.
- Анимации и мерцание курсора отключаются в Lua. / Animations and cursor blinking can be turned off in Lua.
- Ввод через IME и письмо справа налево. / IME input and right-to-left text.
- Экранные дикторы (Orca и другие) читают терминал через AT-SPI: окно, терминал и строки текста с положением курсора публикуются через [AccessKit](https://accesskit.dev/). Дерево строится, только когда диктор запущен. / Screen readers such as Orca read the terminal through AT-SPI (via AccessKit); the tree is built only while a reader is running.
- Ошибки не передаются одним цветом: у команды есть текстовая расшифровка кода выхода (`Ctrl+Shift+L`). / Errors are not conveyed by color alone.

## Известные ограничения / Known limitations

- Диктор получает видимые строки и курсор. Цвет, подсветка и картинки не передаются; выделение мышью пока не отражается в дереве. / The reader receives visible rows and the cursor; colors, highlights and images are not exposed, and the mouse selection is not mirrored yet.
- Дерево обновляется после вывода программы и при прокрутке истории, а не на каждом кадре анимации. / The tree is refreshed after program output and on history scrolling, not on every animation frame.
- Проверено на Linux (AT-SPI). Windows и macOS собираются тем же кодом AccessKit, но не проверялись. / Verified on Linux (AT-SPI); Windows and macOS use the same AccessKit code but are untested.

## Сообщить о барьере / Report a barrier

Откройте [issue](https://github.com/Utkautka1/DimaSter/issues/new/choose) с указанием ОС, композитора и используемых средств. / Open an issue with your OS, compositor and assistive tools.
