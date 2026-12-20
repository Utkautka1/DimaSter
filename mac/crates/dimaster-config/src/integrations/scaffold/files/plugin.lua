-- Пример плагина DimaSter. Каждый файл plugins/*.lua загружается при старте
-- и после изменения настроек.
--
-- События:  dimaster.on("startup"|"title"|"cwd"|"command"|"focus"|"output"|"mode"|"resize"|"mouse", fn)
-- Команды:  dimaster.command(имя, название_в_палитре, function() end)
--           клавиша: { key = "d", mods = "ctrl+shift", action = "plugin:insert_date" }
-- Действия: dimaster.send(текст), dimaster.action(имя), dimaster.notify(заголовок, текст),
--           dimaster.notice(текст), dimaster.copy(текст), dimaster.pick(opts, cb), dimaster.log(текст)
-- Хуки/UI:  dimaster.on_key(fn), dimaster.on_input(fn), dimaster.on_cells(fn), dimaster.output_rules(rules)
-- Чтение:   dimaster.title(), dimaster.cwd(), dimaster.cursor(), dimaster.size(), dimaster.row(y), dimaster.cell(r, c)
-- Полный справочник: docs/lua/api.md

dimaster.command("insert_date", dimaster.tr("Вставить сегодняшнюю дату"), function()
  dimaster.send(os.date("%Y-%m-%d"))
end)
