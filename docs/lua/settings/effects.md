# Анимации (`settings/effects.lua`)

[← к оглавлению](../README.md)

Файл `settings/effects.lua` управляет визуальными анимациями курсора и прокрутки: миганием, плавным переходом между ячейками, декоративным следом курсора и плавным скроллингом ленты вывода.

> **Новичку — с чего начать:**  
> 1. Откройте `settings/effects.lua` через `Super+Shift+E` или в `~/.config/dimaster/settings/effects.lua`.  
> 2. Включите или отключите нужные флаги в таблице `effects = { ... }` и сохраните файл — изменения подхватятся сразу.  
> 3. Тонкие настройки скорости, формы и длины хвоста курсора задаются отдельно в разделе [`cursor`](../interface/cursor.md).

---

## Содержание

1. [Подключение в слоях и расположение](#подключение-в-слоях-и-расположение)
2. [Параметры таблицы `effects`](#параметры-таблицы-effects)
3. [Взаимодействие с `cursor`, `renderer` и энергопотреблением](#взаимодействие-с-cursor-renderer-и-энергопотреблением)
4. [Готовые рецепты](#готовые-рецепты)
5. [Диагностика и частые проблемы](#диагностика-и-частые-проблемы)
6. [Связанные документы](#связанные-документы)

---

## Подключение в слоях и расположение

Слой `settings/effects.lua` загружается через [`layers.lua`](../core/layers.lua) и должен возвращать таблицу с вложенным ключом `effects`:

```lua
return {
  effects = {
    cursor_blink = false,
    cursor_animation = true,
    cursor_trail = false,
    smooth_scroll = true,
  },
}
```

Все четыре параметра имеют логический тип `boolean`. Пропущенные ключи сохраняют значения по умолчанию или значения из предыдущих слоёв.

---

## Параметры таблицы `effects`

| Ключ | Тип | По умолчанию | Допустимые значения | Описание и взаимодействие |
|---|---|---|---|---|
| `effects.cursor_blink` | `boolean` | `false` | `true`, `false` | Включает периодическое мигание курсора (использует темп из [`cursor.blink`](../interface/cursor.md)). |
| `effects.cursor_animation` | `boolean` | `true` | `true`, `false` | Включает плавную интерполяцию при движении курсора между ячейками. Скорость задаётся в `cursor.speed`. |
| `effects.cursor_trail` | `boolean` | `false` | `true`, `false` | Рисует затухающий «хвост» (неон/шлейф) при резких прыжках курсора. Длина и прозрачность регулируются через `cursor.trail_length` и `cursor.trail_opacity`. |
| `effects.smooth_scroll` | `boolean` | `true` | `true`, `false` | Включает инерционную/плавную прокрутку колеса мыши и трекпада. Вместе с `renderer.smooth_scroll` и `renderer.frame_cache` влияет на перерисовку кадров скролла. |

---

## Взаимодействие с `cursor`, `renderer` и энергопотреблением

- **`effects.cursor_animation` и `cursor.speed`**: если `cursor_animation = false`, курсор перемещается мгновенно, а настройки `cursor.speed`, `cursor.snap_distance` не применяются.
- **`effects.cursor_trail` и `cursor.trail_length`**: хвост виден только при включённом `cursor_trail = true` и ненулевом `trail_length`. В сочетании с `cursor.trail_color` можно выделить прыжки курсора в редакторах вроде Neovim.
- **CPU- и GPU-рендерер**: любые непрерывные эффекты (`cursor_blink = true`, активная анимация перехода, шейдер `window.shader_animate = true`, анимированные изображения) запускают регулярную перерисовку окна. В [таблице `renderer`](renderer.md) можно ограничить максимальную частоту через `renderer.fps_limit`, а при работе от батареи отключать лишние эффекты.
- **Прокрутка и кэш**: при `effects.smooth_scroll = true` прокрутка обновляет экран дробными шагами; на слабых системах или при экономии заряда отключение `smooth_scroll` снижает частоту полных перерисовок кадра.

---

## Готовые рецепты

### 1. Минимальный и экономичный режим для ноутбука

Отключает все фоновые анимации курсора и скролла — экран перерисовывается только при реальном выводе или вводе:

```lua
return {
  effects = {
    cursor_blink = false,
    cursor_animation = false,
    cursor_trail = false,
    smooth_scroll = false,
  },
}
```

### 2. Выразительный неон для навигации в редакторе

Плавное скольжение и заметный хвост при переходе курсора между строками или окнами, настроенные в связке с [`cursor`](../interface/cursor.md):

```lua
return {
  effects = {
    cursor_blink = false,
    cursor_animation = true,
    cursor_trail = true,
    smooth_scroll = true,
  },
  cursor = {
    speed = 18,
    trail_length = 12,
    trail_opacity = 0.25,
  },
}
```

### 3. Классический мигающий курсор без шлейфа

```lua
return {
  effects = {
    cursor_blink = true,
    cursor_animation = true,
    cursor_trail = false,
    smooth_scroll = true,
  },
}
```

---

## Диагностика и частые проблемы

| Проблема | Вероятная причина | Как исправить |
|---|---|---|
| Правки в `settings/effects.lua` не применяются | Ключи написаны на верхнем уровне без обёртки `effects = { ... }` | Оберните параметры в `return { effects = { ... } }`. |
| Нет шлейфа при прыжке курсора | Включён только `cursor.trail_length`, а `effects.cursor_trail` остался `false` | Установите `effects.cursor_trail = true` и проверьте `cursor.trail_opacity > 0`. |
| Терминал потребляет CPU в простое | Активно мигание `cursor_blink = true` или анимированный шейдер | Поставьте `cursor_blink = false` или задайте `renderer.fps_limit = 60`. |
| Прокрутка рывками при включённом `smooth_scroll` | Настройки конфликтуют с низкой частотой или программным композитором | Проверьте `renderer.fps_limit` и при необходимости отключите `smooth_scroll = false`. |

---

## Связанные документы

- [Курсор (`interface/cursor.md`)](../interface/cursor.md) — форма, цвет, скорость и параметры хвоста
- [Рендерер (`settings/renderer.md`)](renderer.md) — `fps_limit`, `smooth_scroll`, `frame_cache`
- [Окно (`settings/window.md`)](window.md) — прозрачность и шейдеры
- [Слои конфигурации (`core/layers.md`)](../core/layers.md) — порядок загрузки слоёв
