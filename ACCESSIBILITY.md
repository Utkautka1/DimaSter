# Доступность / Accessibility

## Обязательства / Commitment

DimaSter — терминал, поэтому доступность — это читаемость и управляемость с клавиатуры.
DimaSter is a terminal, so accessibility means legibility and full keyboard control.

## Что есть / What is supported

- Всё управление с клавиатуры; клавиши меняются в Lua (`keys`, меню «Изменение биндов»). / Full keyboard control, rebindable in Lua.
- Размер, начертание и семейство шрифта, межстрочный интервал и цвета настраиваются; 800+ тем, в том числе с высокой контрастностью. / Configurable fonts, spacing and colors; 800+ themes, including high-contrast ones.
- Анимации и мерцание курсора отключаются в Lua. / Animations and cursor blinking can be turned off in Lua.
- Ввод через IME и письмо справа налево. / IME input and right-to-left text.
- Ошибки не передаются одним цветом: у команды есть текстовая расшифровка кода выхода (`Ctrl+Shift+L`). / Errors are not conveyed by color alone.

## Известные ограничения / Known limitations

- Окно рисуется на видеокарте и не публикует дерево доступности (AT-SPI), поэтому экранные дикторы не читают содержимое терминала напрямую.
- Screen readers cannot read terminal contents directly: the window is GPU-rendered and exposes no AT-SPI tree.

## Сообщить о барьере / Report a barrier

Откройте [issue](https://github.com/Utkautka1/DimaSter/issues/new/choose) с указанием ОС, композитора и используемых средств. / Open an issue with your OS, compositor and assistive tools.
