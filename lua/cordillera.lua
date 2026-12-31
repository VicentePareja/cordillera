#!/usr/bin/env lua
-- cordillera in Lua (5.4): a mountain range for each word, the same one that src/lib.rs draws.
--
--   lua lua/cordillera.lua santiago

local VERSION = "0.2.0"

local HELP = [[
cordillera: a mountain range in your terminal, a different one for each word

Usage: cordillera [words] [options]

  The same words always draw the same mountains. Without any, it makes some up.

Options:
  -t, --time <dawn|day|dusk|night>  the light (dusk)
  -w, --width <columns>             from 20 to 400 (80)
  -l, --lines <lines>               from 8 to 200 (24)
      --color                       colours even when it is not a terminal
      --plain                       only text, without colours
      --svg                         a picture, to save in a file
  -h, --help                        this
  -V, --version                     the version
]]

local floor, sqrt = math.floor, math.sqrt

-- A colour is one number, 0xrrggbb. The sky has three, from the top.
local PALETTES = {
  dawn = { sky = { 0x35426e, 0x9a7fa8, 0xf6c9a8 }, sun = 0xfff0c9, rock = 0x5d5a78, snow = 0xffe3dc, haze = 0xe3b3ab },
  day = { sky = { 0x2f7fd0, 0x7db8ea, 0xd9eefb }, sun = 0xfffbe6, rock = 0x6f6a68, snow = 0xffffff, haze = 0xb9d3e6 },
  dusk = { sky = { 0x2a1f4e, 0xb0476b, 0xffa552 }, sun = 0xffe08a, rock = 0x4d3554, snow = 0xffb59e, haze = 0xd9705f },
  night = { sky = { 0x05070f, 0x0d1530, 0x1f2d52 }, sun = 0xf1f3e4, rock = 0x141a30, snow = 0x8fa3cf, haze = 0x26345c },
}

-- From the farthest to the nearest: how high its foot is, how much it climbs, how many ridges fit,
-- the air in front of it, and where its snow starts.
local RANGES = {
  { base = 0.40, rise = 0.30, peaks = 6.0, haze = 0.72, snow = 0.60 },
  { base = 0.30, rise = 0.56, peaks = 4.0, haze = 0.30, snow = 0.56 },
  { base = 0.18, rise = 0.26, peaks = 5.0, haze = 0.22, snow = 2.0 },
  { base = 0.05, rise = 0.17, peaks = 3.0, haze = 0.0, snow = 2.0 },
}

local function parts(c)
  return c >> 16, c >> 8 & 255, c & 255
end

local function unit(t)
  return t < 0.0 and 0.0 or t > 1.0 and 1.0 or t
end

-- From one colour (0.0) to another one (1.0).
local function mix(a, b, t)
  t = unit(t)
  local ar, ag, ab = parts(a)
  local br, bg, bb = parts(b)
  return floor(ar + (br - ar) * t + 0.5) << 16 | floor(ag + (bg - ag) * t + 0.5) << 8 | floor(ab + (bb - ab) * t + 0.5)
end

-- FNV-1a. Capitals are the same as small letters, from A to Z and from À to Þ.
local function seed_of(word)
  local hash, before = 0xcbf29ce484222325, 0
  for i = 1, #word do
    local b = word:byte(i)
    local capital = b >= 0x41 and b <= 0x5a or before == 0xc3 and b >= 0x80 and b <= 0x9e and b ~= 0x97
    hash = (hash ~ (capital and b + 32 or b)) * 0x100000001b3
    before = b
  end
  return hash
end

-- SplitMix64 over a seed and a position, as a number from 0.0 to 1.0.
local function chance(seed, at)
  local z = seed + at * 0x9e3779b97f4a7c15
  z = (z ~ z >> 30) * 0xbf58476d1ce4e5b9
  z = (z ~ z >> 27) * 0x94d049bb133111eb
  return ((z ~ z >> 31) >> 11) / 2.0 ^ 53
end

-- e to the minus x, only with sums and products.
local function fade(x)
  local s = x / -1024.0
  local e = 1.0 + s * (1.0 + s / 2.0 * (1.0 + s / 3.0 * (1.0 + s / 4.0)))
  for _ = 1, 10 do
    e = e * e
  end
  return e
end

local function noise(seed, x)
  local i = floor(x)
  local f = x - i
  local a, b = chance(seed, i), chance(seed, i + 1)
  return a + (b - a) * f * f * (3.0 - 2.0 * f)
end

-- The profile of a range: sharp ridges, with smaller ones on top of them.
local function ridge(seed, x)
  local sum, size, total, step = 0.0, 1.0, 0.0, 1.0
  for octave = 0, 5 do
    local n = noise(seed + octave * 7919, x * step)
    sum = sum + (1.0 - math.abs(2.0 * n - 1.0)) * size
    total = total + size
    size = size * 0.5
    step = step * 2.1
  end
  return sum / total
end

-- The pixels, one after the other from 0.
local function draw(seed, width, height, hour)
  local p, pixels = PALETTES[hour], {}

  -- The sky, with its sun (or its moon, and the stars).
  local night = hour == "night"
  local sun_x = width * (0.18 + 0.64 * chance(seed, -1))
  local sun_y = height * ((hour == "day" or night) and 0.16 or 0.36)
  local size = height * (hour == "dusk" and 0.085 or 0.06)
  for y = 0, height - 1 do
    local f = y / (height * 0.72)
    local sky = f < 0.5 and mix(p.sky[1], p.sky[2], f * 2.0) or mix(p.sky[2], p.sky[3], f * 2.0 - 1.0)
    for x = 0, width - 1 do
      local at = y * width + x
      local dx, dy = x + 0.5 - sun_x, y + 0.5 - sun_y
      local far = sqrt(dx * dx + dy * dy)
      if far < size then
        pixels[at] = p.sun
      elseif night and chance(seed ~ 0x57a5, at) > 0.985 then
        pixels[at] = mix(sky, p.snow, 0.35 + 0.65 * chance(seed, at))
      else
        pixels[at] = mix(sky, p.sun, 0.42 * fade((far - size) / (height * 0.16)))
      end
    end
  end

  -- The ranges, the nearest one last.
  for i, range in ipairs(RANGES) do
    local own = seed + 1 + (i - 1) * 104729
    local function top(x)
      local r = ridge(own, x / width * range.peaks + 10.0)
      return range.base + range.rise * (r * sqrt(sqrt(r)))
    end
    local rock = mix(mix(p.rock, 0x000000, 0.2 * (i - 1)), p.haze, range.haze)
    for x = 0, width - 1 do
      local peak = top(x)
      for y = 0, height - 1 do
        local up = 1.0 - (y + 0.5) / height
        if up <= peak then
          -- Each spur runs down from the ridge: the slope up there tells which side of it this is.
          local down = (peak - up) * height
          local lean = x + down * 0.45 * (sun_x > x and -1.0 or 1.0) + 2.5 * noise(own ~ 0xfa11, y / 3.0)
          local slope = (top(lean + 1.5) - top(lean - 1.5)) * height * (sun_x > lean and -1.0 or 1.0)
          local lit = unit(0.5 + slope * 0.28)
          local snowline = range.snow + 0.10 * (noise(own ~ 0x5000, lean / 2.5) - 0.5) + 0.05 * (1.0 - lit)
          local ground = up > snowline and mix(p.snow, p.haze, range.haze * 0.6) or rock
          local color = mix(mix(ground, 0x080818, 0.38 * (1.0 - lit)), p.sun, 0.12 * lit)
          local mist = 0.35 * unit(1.0 - (up - range.base) / range.rise) * sqrt(range.haze)
          pixels[y * width + x] = mix(color, p.haze, mist)
        end
      end
    end
  end

  -- The city in the valley: its lights, when there is little sun.
  if hour ~= "day" then
    for at = (height - math.max(height // 9, 1)) * width, height * width - 1 do
      if chance(seed ~ 0xc17f, at) > 0.86 then
        local warm = mix(0xffd682, 0xfffae6, chance(seed ~ 0xb1b, at))
        pixels[at] = mix(pixels[at], warm, night and 0.95 or 0.6)
      end
    end
  end
  return pixels
end

-- For a terminal with colours: each character is two pixels, one over the other.
local function ansi(pixels, width, height)
  local out = {}
  for y = 0, height - 1, 2 do
    local above, below
    for at = y * width, (y + 1) * width - 1 do
      local a, b = pixels[at], pixels[at + width]
      if a ~= above or b ~= below then
        local r, g, l = parts(a)
        out[#out + 1] = ("\x1b[38;2;%d;%d;%d;48;2;%d;%d;%dm"):format(r, g, l, parts(b))
        above, below = a, b
      end
      out[#out + 1] = "▀"
    end
    out[#out + 1] = "\x1b[0m\n"
  end
  return table.concat(out)
end

-- Without colours: the lighter, the denser.
local function plain(pixels, width, height)
  local out = {}
  for y = 0, height - 1, 2 do
    local row = {}
    for x = 0, width - 1 do
      local r, g, b = parts(pixels[y * width + x])
      local ink = math.min(floor((0.299 * r + 0.587 * g + 0.114 * b) / 255.0 * 10.0), 9) + 1
      row[x + 1] = (" .:-=+*#%@"):sub(ink, ink)
    end
    out[#out + 1] = table.concat(row):gsub(" +$", "") .. "\n"
  end
  return table.concat(out)
end

-- As a picture. Pixels of the same colour in a row go together.
local function svg(pixels, width, height)
  local out = {
    ('<svg xmlns="http://www.w3.org/2000/svg" width="%d" height="%d" viewBox="0 0 %d %d" shape-rendering="crispEdges">\n'):format(
      width * 8, height * 8, width, height
    ),
  }
  for y = 0, height - 1 do
    local x = 0
    while x < width do
      local c, run = pixels[y * width + x], 1
      while x + run < width and pixels[y * width + x + run] == c do
        run = run + 1
      end
      out[#out + 1] = ('<path fill="#%06x" d="M%d %dh%dv1h-%dz"/>\n'):format(c, x, y, run, run)
      x = x + run
    end
  end
  out[#out + 1] = "</svg>\n"
  return table.concat(out)
end

-- An error that is of who wrote the command, and not of this program.
local function wrong(why)
  error({ why = why })
end

local function number(name, text, low, high)
  local n = text and text:match("^%+?(%d+)$")
  n = n and tonumber(n)
  if not n or n < low or n > high then
    wrong(("%s takes a number from %d to %d"):format(name, low, high))
  end
  return n
end

local function run(args)
  local words, hour, width, lines, output = {}, "dusk", 80, 24, nil
  local i = 0
  local function next_arg()
    i = i + 1
    return args[i]
  end
  for arg in next_arg do
    if arg == "-h" or arg == "--help" then
      return HELP
    elseif arg == "-V" or arg == "--version" then
      return "cordillera " .. VERSION .. "\n"
    elseif arg == "-t" or arg == "--time" then
      hour = next_arg()
      if not PALETTES[hour or ""] then
        wrong("--time takes dawn, day, dusk or night")
      end
    elseif arg == "-w" or arg == "--width" then
      width = number("--width", next_arg(), 20, 400)
    elseif arg == "-l" or arg == "--lines" then
      lines = number("--lines", next_arg(), 8, 200)
    elseif arg == "--color" then
      output = ansi
    elseif arg == "--plain" then
      output = plain
    elseif arg == "--svg" then
      output = svg
    elseif arg:find("^%-.") then
      wrong("I do not know " .. arg)
    else
      words[#words + 1] = arg
    end
  end
  local seed = #words > 0 and seed_of(table.concat(words, " ")) or math.random(0)
  -- Lua does not know what a terminal is, so it asks the shell.
  output = output or not os.getenv("NO_COLOR") and os.execute("[ -t 1 ]") and ansi or plain
  return output(draw(seed, width, lines * 2, hour), width, lines * 2)
end

local fine, text = pcall(run, arg)
if fine then
  io.write(text)
elseif type(text) == "table" then
  io.stderr:write("cordillera: ", text.why, ". Try --help\n")
  os.exit(2)
else
  error(text, 0)
end
