-- Часть API плагинов, написанная на самом Lua: реестр обработчиков, команд и callback'ов.
-- Ошибка одного плагина записывается в лог и не мешает остальным.

local handlers, commands, order = {}, {}, {}
local callbacks, next_cb, MAX_CB = {}, 0, 512

local function keep_callback(cb)
  if type(cb) ~= "function" then return nil end
  next_cb = next_cb + 1
  local drop = next_cb - MAX_CB
  if drop > 0 then callbacks[drop] = nil end
  callbacks[next_cb] = cb
  return next_cb
end

local function guard(what, callback, ...)
  local ok, problem = pcall(callback, ...)
  if not ok then dimaster.log(what .. ": " .. tostring(problem)) end
end

function dimaster.on(event, callback)
  assert(type(callback) == "function", dimaster.tr("dimaster.on: нужна функция"))
  handlers[event] = handlers[event] or {}
  table.insert(handlers[event], callback)
end

function dimaster.command(name, title, callback)
  assert(type(callback) == "function", dimaster.tr("dimaster.command: нужна функция"))
  if not commands[name] then order[#order + 1] = name end
  commands[name] = { title = title, run = callback }
end

local statusbar, drawing

function dimaster.statusbar(callback)
  assert(type(callback) == "function", dimaster.tr("dimaster.statusbar: нужна функция"))
  statusbar = callback
end

function dimaster.draw(callback)
  assert(type(callback) == "function", dimaster.tr("dimaster.draw: нужна функция"))
  drawing = callback
end

function dimaster.circle(c)
  return { kind = "rect", x = c.x - c.r, y = c.y - c.r, width = c.r * 2, height = c.r * 2,
    radius = c.r, color = c.color, opacity = c.opacity, on_click = c.on_click }
end

function dimaster.graph(g)
  local values, top = g.values or {}, g.max or 0
  if not g.max then
    for _, value in ipairs(values) do top = math.max(top, value) end
  end
  local function point(i)
    local share = math.min(math.max(values[i] / math.max(top, 1e-9), 0), 1)
    return g.x + g.width * (i - 1) / math.max(#values - 1, 1), g.y + g.height * (1 - share)
  end
  local lines = {}
  for i = 2, #values do
    local x1, y1 = point(i - 1)
    local x2, y2 = point(i)
    lines[#lines + 1] = { kind = "line", x1 = x1, y1 = y1, x2 = x2, y2 = y2,
      width = g.line_width or 2, color = g.color, opacity = g.opacity }
  end
  return lines
end

local bound, timers = {}, {}
local MAX_BOUND, MAX_TIMERS = 128, 16

function dimaster.bind(chord, callback)
  assert(type(chord) == "string" and type(callback) == "function", dimaster.tr("dimaster.bind: нужны клавиша и функция"))
  if #bound < MAX_BOUND then bound[#bound + 1] = { chord = chord, run = callback } end
end

function dimaster.every(seconds, callback)
  assert(type(seconds) == "number" and type(callback) == "function", dimaster.tr("dimaster.every: нужны секунды и функция"))
  if #timers < MAX_TIMERS then timers[#timers + 1] = { seconds = math.max(seconds, 1), run = callback } end
end

local key_hooks, input_hooks, cell_hooks = {}, {}, {}

function dimaster.on_key(callback)
  assert(type(callback) == "function", dimaster.tr("dimaster.on_key: нужна функция"))
  if #key_hooks < 32 then key_hooks[#key_hooks + 1] = callback end
end

function dimaster.on_input(callback)
  assert(type(callback) == "function", dimaster.tr("dimaster.on_input: нужна функция"))
  if #input_hooks < 32 then input_hooks[#input_hooks + 1] = callback end
end

function dimaster.on_cells(callback)
  assert(type(callback) == "function", dimaster.tr("dimaster.on_cells: нужна функция"))
  if #cell_hooks < 16 then cell_hooks[#cell_hooks + 1] = callback end
end

function dimaster.pick(opts, callback)
  local title, items = "", opts
  if type(opts) == "table" and opts.items then
    title = tostring(opts.title or "")
    items = opts.items
    callback = callback or opts.on_select
  end
  assert(type(items) == "table", dimaster.tr("dimaster.pick: нужен список"))
  local id = keep_callback(callback) or 0
  dimaster.__pick(id, title, items)
end

function dimaster.prompt(opts, callback)
  local title, initial = "", ""
  if type(opts) == "string" then title = opts
  elseif type(opts) == "table" then
    title = tostring(opts.title or "")
    initial = tostring(opts.default or opts.initial or "")
    callback = callback or opts.on_submit
  end
  local id = keep_callback(callback) or 0
  dimaster.__prompt(id, title, initial)
end

function dimaster.confirm(opts, callback)
  local title = type(opts) == "table" and tostring(opts.title or "") or tostring(opts or "")
  if type(opts) == "table" then callback = callback or opts.on_confirm end
  local id = keep_callback(callback) or 0
  dimaster.__confirm(id, title)
end

function dimaster.spawn(program, args_or_opts, callback)
  assert(type(program) == "string" and program ~= "", dimaster.tr("dimaster.spawn: нужна программа"))
  local opts = args_or_opts
  if type(args_or_opts) == "function" then
    callback = args_or_opts
    opts = nil
  end
  if type(opts) == "table" and opts.on_exit then callback = callback or opts.on_exit end
  local id = keep_callback(callback) or 0
  dimaster.__spawn(id, program, opts)
  return id
end

local function literal(value, depth)
  local kind = type(value)
  if kind == "string" then return string.format("%q", value) end
  if kind == "boolean" or (kind == "number" and value == value and math.abs(value) < math.huge) then
    return tostring(value)
  end
  assert(kind == "table" and depth < 8, dimaster.tr("dimaster.set: нужны числа, строки, флаги и таблицы"))
  local parts = {}
  for _, item in ipairs(value) do parts[#parts + 1] = literal(item, depth + 1) end
  for key, item in pairs(value) do
    if type(key) == "string" then
      parts[#parts + 1] = "[" .. string.format("%q", key) .. "]=" .. literal(item, depth + 1)
    end
  end
  return "{" .. table.concat(parts, ",") .. "}"
end

function dimaster.set(settings)
  assert(type(settings) == "table", dimaster.tr("dimaster.set: нужна таблица"))
  dimaster.set_literal(literal(settings, 0))
end

local function wrap_click(entry)
  if type(entry) ~= "table" then return entry end
  local fn = entry.on_click
  if type(fn) == "function" then
    local id = keep_callback(fn)
    entry.click = "__cb:" .. tostring(id)
  elseif type(fn) == "string" then
    entry.click = fn
  end
  return entry
end

local function wrap_list(list)
  if type(list) ~= "table" then return end
  for _, item in ipairs(list) do wrap_click(item) end
end

local registry = {}

function registry.keys()
  local list = {}
  for index, entry in ipairs(bound) do list[index] = entry.chord end
  return list
end

function registry.key(index)
  local entry = bound[index]
  if not entry then return false end
  local ok, result = pcall(entry.run)
  if not ok then dimaster.log(entry.chord .. ": " .. tostring(result)) end
  return ok and result ~= false
end

function registry.intervals()
  local list = {}
  for index, entry in ipairs(timers) do list[index] = entry.seconds end
  return list
end

function registry.tick(index)
  local entry = timers[index]
  if entry then guard(dimaster.tr("таймер ") .. index, entry.run) end
end

function registry.draw(info)
  if not drawing then return end
  local res = drawing(info)
  wrap_list(res)
  return res
end

function registry.status(info)
  if not statusbar then return end
  local res = statusbar(info)
  if type(res) ~= "table" then return res end
  for _, side in ipairs({ "left", "center", "right" }) do wrap_list(res[side]) end
  if type(res.rows) == "table" then
    for _, row in ipairs(res.rows) do
      if type(row) == "table" then
        for _, side in ipairs({ "left", "center", "right" }) do wrap_list(row[side]) end
      end
    end
  end
  return res
end

function registry.emit(event, ...)
  for _, callback in ipairs(handlers[event] or {}) do
    guard(dimaster.tr("событие ") .. event, callback, ...)
  end
end

function registry.run(name)
  local command = commands[name]
  if command then guard(dimaster.tr("команда ") .. name, command.run) end
end

function registry.has_command(name)
  return commands[name] ~= nil
end

function registry.resolve(id, ...)
  local cb = callbacks[id]
  if cb then guard("callback " .. tostring(id), cb, ...) end
end

function registry.resolve_spawn(id, res)
  local cb = callbacks[id]
  callbacks[id] = nil
  if cb then guard("spawn " .. tostring(id), cb, res) end
end

function registry.key_event(ev)
  for _, cb in ipairs(key_hooks) do
    local ok, res = pcall(cb, ev)
    if not ok then dimaster.log("on_key: " .. tostring(res))
    elseif res == true or type(res) == "table" then return res end
  end
  return false
end

function registry.input_text(text, source)
  local cur = text
  for _, cb in ipairs(input_hooks) do
    local ok, res = pcall(cb, cur, source)
    if not ok then dimaster.log("on_input: " .. tostring(res))
    elseif res == false then return false
    elseif type(res) == "string" then cur = res end
  end
  return cur
end

function registry.has_hot_hooks()
  return { #key_hooks > 0, #input_hooks > 0, #cell_hooks > 0 }
end

function registry.cell_patches(info)
  if #cell_hooks == 0 then return nil end
  local out = {}
  for _, cb in ipairs(cell_hooks) do
    local ok, res = pcall(cb, info)
    if not ok then dimaster.log("on_cells: " .. tostring(res))
    elseif type(res) == "table" then
      for _, p in ipairs(res) do out[#out + 1] = p end
    end
  end
  return out
end

function registry.list()
  local list = {}
  for _, name in ipairs(order) do
    list[#list + 1] = { name, commands[name].title }
  end
  return list
end

return registry
