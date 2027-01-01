--~ Warcraft Plugin for Cyborg MMO7
--~ Filename: core/EventRouter.lua
--~ Description: Event registration and startup/load-state orchestration

local REGISTERED_EVENTS = {
	"VARIABLES_LOADED",
	"PLAYER_ENTERING_WORLD",
	"PLAYER_REGEN_DISABLED",
	"PLAYER_REGEN_ENABLED",
	"ACTIVE_TALENT_GROUP_CHANGED",
	"PLAYER_SPECIALIZATION_CHANGED",
}

local eventHandlers = {}
local Core = CyborgMMO.Core
Core.Events = Core.Events or {}
local Globals = Core.Globals

local function EnsureSaveDataInitialized()
	Globals.EnsureSaveData()
end

local function MigrateLegacySaveFormatIfNeeded()
	local saveData = Globals.GetSaveData()
	if saveData[Core.Runtime.saveName] and not saveData.Settings then
		local oldData = saveData[Core.Runtime.saveName]
		saveData = {}
		saveData.Settings = oldData.Settings
		saveData.Rat = {}
		saveData.Rat[1] = Core.SaveData.ConvertOldRatData(oldData.Rat)
		saveData[Core.Runtime.saveName] = oldData
		Globals.SetSaveData(saveData)
	end
end

local function ApplyRuntimeSettings()
	local data = Core.Storage.GetSaveData()
	Core.Settings.EnsureDefaults(data)

	Core.UI.SetOpenButtonSize(Core.Runtime.settings.Cyborg)
	Core.UI.SetMainPageSize(Core.Runtime.settings.Plugin)
	Core.UI.SetMiniMapButton(Core.Runtime.settings.MiniMapButton)
	Core.UI.SetCompartmentButton(Core.Runtime.settings.CompartmentButton)
	Core.UI.MiniMapButtonReposition(Core.Runtime.settings.MiniMapButtonAngle)
	Core.UI.SetCyborgHeadButton(Core.Runtime.settings.CyborgButton)
	Core.UI.SetPerSpecBindings(Core.Runtime.settings.PerSpecBindings)
	Core.UI.MouseModeChange(1)
end

local function LoadBindings()
	-- Turkish Q layout: the "[" and "-" scancodes type Ğ and *, so WoW never sees these binds
	for _, t in ipairs({CyborgMMO_ProfileKeyBindings or {}, CyborgMMO_ProfileModeKeyBindings or {}}) do
		for i, k in ipairs(t) do
			if k == "ALT-CTRL-[" then t[i] = "ALT-CTRL-G" elseif k == "ALT-CTRL--" then t[i] = "ALT-CTRL-I" end
		end
	end
	-- kayitli tablo eski (39 tus) olabilir: yeni dugmelerin (40..45) varsayilanlarini doldur
	local saved = CyborgMMO_ProfileKeyBindings
	if saved then
		for k, v in pairs(Core.Globals.GetDefaultKeyBindings()) do
			if saved[k] == nil then saved[k] = v end
		end
	end
	Core.Rat.Model:LoadData()
	Core.UI.SetupAllModeCallbacks()
end

local function TryAdvanceLoadState()
	if not Core.IsLoadReady() then
		return
	end

	if not Core.Runtime.settingsLoaded then
		ApplyRuntimeSettings()
		Core.Runtime.settingsLoaded = true
	end

	-- tus baglama savasta korumali: savas bitince PLAYER_REGEN_ENABLED bu fonksiyonu yine cagirir
	if not Core.Runtime.bindingsLoaded and not InCombatLockdown() then
		LoadBindings()
		Core.Runtime.bindingsLoaded = true
	end
end

function eventHandlers.VARIABLES_LOADED()
	Core.Runtime.varsLoaded = true
	EnsureSaveDataInitialized()
	Core.SaveData.PreLoadSaveData(Globals.GetSaveData(), Core.Runtime.saveName)
end

function eventHandlers.CYBORGMMO_ASYNC_DATA_LOADED()
	Core.Runtime.asyncDataLoaded = true
	MigrateLegacySaveFormatIfNeeded()
end

function eventHandlers.PLAYER_ENTERING_WORLD()
	Core.Runtime.enteredWorld = true
end

function eventHandlers.PLAYER_REGEN_DISABLED()
	if Core.UI.Main.IsOpen() then
		Core.Runtime.autoClosed = true
		Core.UI.Main.Close()
	end
end

function eventHandlers.PLAYER_REGEN_ENABLED()
	if Core.Runtime.settings then
		Core.UI.SetMainPageSize(Core.Runtime.settings.Plugin) -- savasta istenen boyut
	end
	if Core.Runtime.autoClosed then
		Core.Runtime.autoClosed = false
		Core.UI.Main.Open()
	end
end

function eventHandlers.ACTIVE_TALENT_GROUP_CHANGED()
	Core.Runtime.bindingsLoaded = false
end

-- gruptaki herkes icin gelir: yalniz oyuncunun kendi uzmanligi tuslari yeniden kurdurur
function eventHandlers.PLAYER_SPECIALIZATION_CHANGED(unit)
	if unit == nil or unit == "player" then
		Core.Runtime.bindingsLoaded = false
	end
end

function Core.Events.Dispatch(event, ...)
	local handler = eventHandlers[event]
	if handler then
		handler(...)
	else
		Core.Debug.Log("Event is " .. tostring(event))
	end

	TryAdvanceLoadState()
end

local function disableOldAddon()
	if C_AddOns.DoesAddOnExist("CyborgMMO7") then
		local enabledState = C_AddOns.GetAddOnEnableState(UnitName("player"), "CyborgMMO7")
		local isEnabled = (enabledState == true) or (type(enabledState) == "number" and enabledState > 0)
		if isEnabled then
			C_AddOns.DisableAddOn("CyborgMMO7")
			Core.Debug.Log("Old CyborgMMO7 addon was disabled")
		end
	end
end

function Core.Events.Loaded()
	local frames = Core.UI and Core.UI.Frames
	local mainPage = frames and frames.GetMainPage and frames.GetMainPage() or _G.CyborgMMO_MainPage
	if not mainPage then
		return
	end
	disableOldAddon()
	for _, eventName in ipairs(REGISTERED_EVENTS) do
		mainPage:RegisterEvent(eventName)
	end
end
