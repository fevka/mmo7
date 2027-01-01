-- Run from the addon directory with a Lua interpreter.
-- An assignment the game cannot resolve yet must survive a save; the main page must not be scaled in combat.
local combat, scale, bindings = false, nil, {}
function InCombatLockdown() return combat end
function CreateFrame() return { SetScript = function() end, Show = function() end, RegisterEvent = function() end } end
function SetOverrideBinding(_, _, key, command) bindings[key] = command end
CyborgMMO_CallbackFactory = { Frame = {}, RemoveCallback = function() end }
CyborgMMO_MainPage = { SetScale = function(_, s) scale = s end, IsVisible = function() return false end }
CyborgMMO7SaveData = { Rat = { { { [1] = { type = "item", detail = 42 }, [2] = { type = "spell", detail = 7 } }, {}, {} } } }
CyborgMMO_ProfileKeyBindings = setmetatable({}, { __index = function(_, i) return "KEY" .. i end })
CyborgMMO = { Core = { Debug = { Log = function() end }, GetCurrentSpecIndex = function() return 1 end, Runtime = { varsLoaded = true, settings = { Plugin = 0.5 } } } }
local Core = CyborgMMO.Core
dofile("Constants.lua")
for _, f in ipairs({ "core/Globals.lua", "core/RatStorage.lua", "objects/Core.lua", "RatPageModel.lua", "core/UIStateApply.lua", "core/EventRouter.lua" }) do
	dofile(f)
end
Core.UI.Main = { IsOpen = function() return false end }
Core.IsLoadReady = function() return false end

-- item 42 is not in the client cache, spell 7 is
Core.Objects.RegisterFactory("item", function() return nil end)
Core.Objects.RegisterFactory("spell", function(id) return CyborgMMO_ObjectInternals.WowObject("spell", id) end)
local model = Core.Rat.Model
model:LoadData()
assert(model.objects[1][1].texture, "unresolved assignment needs an icon")
model:SetObjectOnButton(2, 1, nil) -- the player clears another button: everything is saved again
local saved = CyborgMMO7SaveData.Rat[1][1]
assert(saved[1] and saved[1].type == "item" and saved[1].detail == 42, "unresolved assignment was lost")
assert(saved[2] == nil)
model:SetObjectOnButton(1, 1, nil)
assert(CyborgMMO7SaveData.Rat[1][1][1] == nil, "a placeholder can still be cleared")

combat = true
Core.UI.SetMainPageSize(0.5)
assert(scale == nil, "SetScale is protected in combat")
combat = false
Core.Events.Dispatch("PLAYER_REGEN_ENABLED")
assert(scale == 0.5, "the size is applied after combat")
print("save and combat checks passed")
