--~ Warcraft Plugin for Cyborg MMO7
--~ Filename: core/Bindings.lua
--~ Description: Keybind defaults and hardware mode callback setup

local Core = CyborgMMO.Core
Core.Bindings = Core.Bindings or {}
local Globals = Core.Globals

Core.Bindings.ModeDetected = false
Core.Bindings.ModeCallbackRefs = Core.Bindings.ModeCallbackRefs or {}

function Core.Bindings.SetupModeCallbacks(modeNum)
	local callbackRef = Core.Bindings.ModeCallbackRefs[modeNum]
	if not callbackRef then
		local fn = function()
			Core.Bindings.ModeDetected = true
			Core.UI.MouseModeChange(modeNum)
			Core.Rat.Model:SetMode(modeNum)
		end
		local button, parentFrame, name = CyborgMMO_CallbackFactory:AddCallback(fn)
		callbackRef = {
			button = button,
			parentFrame = parentFrame,
			name = name,
			boundKey = nil,
		}
		Core.Bindings.ModeCallbackRefs[modeNum] = callbackRef
	end

	if callbackRef.boundKey and callbackRef.boundKey ~= Globals.GetProfileModeKeyBindings()[modeNum] then
		SetOverrideBinding(callbackRef.parentFrame, true, callbackRef.boundKey, nil)
	end

	callbackRef.boundKey = Globals.GetProfileModeKeyBindings()[modeNum]
	if not callbackRef.boundKey then
		return
	end

	SetOverrideBindingClick(
		callbackRef.parentFrame,
		true,
		callbackRef.boundKey,
		callbackRef.name,
		"LeftButton"
	)
end
