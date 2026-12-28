-- The config of the private Hyprland that scripts/hyprland-check.sh starts. It loads the person's own Hyprland
-- config, so the shortcuts and their flags are the real ones, but none of them acts: each shortcut only adds a
-- line with its keys to the file HYPR_CHECK_FIRED, and programs, timers, events and monitor rules are left out.
-- What the config runs while it loads still runs, inside the script's bwrap box.
--
-- Environment:
--   HYPR_CHECK_CONFIG   the config to load (hyprland.lua)
--   HYPR_CHECK_FIRED    the file that gets a line for each shortcut Hyprland acts on

local fired = os.getenv("HYPR_CHECK_FIRED")
local function mark(line)
  local f = assert(io.open(fired, "a"))
  f:write(line, "\n")
  f:close()
end

local bind = hl.bind
hl.bind = function(keys, _, options)
  local name = tostring(keys)
  if options and options.release then name = name .. " (release)" end
  if options and options.dont_inhibit then name = name .. " (dont_inhibit)" end
  return bind(keys, function() mark(name) end, options)
end

local function nothing() end
hl.on = nothing
hl.exec_cmd = nothing
hl.dispatch = nothing
hl.timer = nothing
hl.monitor = nothing

local loaded, problem = pcall(dofile, os.getenv("HYPR_CHECK_CONFIG"))
mark(loaded and "config loaded" or ("config failed: " .. tostring(problem)))
-- The log goes to the check's own file, whatever the config says.
hl.config({ debug = { disable_logs = false, enable_stdout_logs = true } })
