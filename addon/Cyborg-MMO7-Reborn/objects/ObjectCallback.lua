--~ Warcraft Plugin for Cyborg MMO7
--~ Filename: objects/ObjectCallback.lua
--~ Description: Callback-backed object model

local O = CyborgMMO_ObjectInternals
local Core = CyborgMMO.Core

local WowCallback_methods = setmetatable({}, {__index = O.WowObject_methods})
local WowCallback_mt = {__index = WowCallback_methods}

-- HD: the client's own icons instead of the 32 px addon art
local HD_ICONS = {
	CharacterPage = "Interface\\Icons\\INV_Misc_Head_Human_01",
	Inventory = "Interface\\Icons\\INV_Misc_Bag_08",
	Spellbook = "Interface\\Icons\\INV_Misc_Book_09",
	Macros = "Interface\\Icons\\INV_Misc_Note_01",
	Achievement = "Interface\\Icons\\Achievement_General",
	QuestLog = "Interface\\Icons\\INV_Scroll_03", -- meslek kitabi (K) dugmesi; bkz. CallbackFactory
	Map = "Interface\\Icons\\INV_Misc_Map_01",
}

local function WowCallback(callbackName)
	local self = O.WowObject("callback", callbackName, "")
	self.callbackName = callbackName
	self.texture = HD_ICONS[callbackName] or (O.MEDIA_PATH .. callbackName .. "Unselected")
	setmetatable(self, WowCallback_mt)
	return self
end

function WowCallback_methods:SetTextures(buttonFrame)
	local icon = HD_ICONS[self.callbackName]
	if not icon then
		buttonFrame:SetNormalTexture(O.MEDIA_PATH .. self.callbackName .. "Unselected")
		buttonFrame:SetPushedTexture(O.MEDIA_PATH .. self.callbackName .. "Down")
		buttonFrame:SetHighlightTexture(O.MEDIA_PATH .. self.callbackName .. "Over")
		return
	end
	buttonFrame:SetNormalTexture(icon)
	buttonFrame:SetPushedTexture(icon)
	buttonFrame:SetHighlightTexture("Interface\\Buttons\\ButtonHilight-Square", "ADD")
	buttonFrame:GetNormalTexture():SetTexCoord(0.07, 0.93, 0.07, 0.93)
	local pushed = buttonFrame:GetPushedTexture()
	pushed:SetTexCoord(0.07, 0.93, 0.07, 0.93)
	pushed:SetVertexColor(0.6, 0.6, 0.6)
end

function WowCallback_methods:DoAction()
	local action = CyborgMMO_CallbackFactory:GetCallback(self.callbackName)
	if action then
		action()
	end
end

function WowCallback_methods:PickupCallback()
	local slot = CyborgMMO.Core.Rat.Controller:FindHoveredSlot()
	Core.Debug.Log("Slot type: " .. type(slot))
end

function WowCallback_methods:Pickup()
	PlaySound(SOUNDKIT.IG_ABILITY_ICON_DROP)
	ClearCursor()
	self:PickupCallback()
end

function WowCallback_methods:SetBinding(key)
	local binding = CyborgMMO_CallbackFactory:GetPanelBinding(self.callbackName)
	if binding then
		-- Use the native binding dispatcher, not an addon OnClick callback.
		Core.Objects.ReleaseClickBindingCallback(key)
		SetOverrideBinding(CyborgMMO_CallbackFactory.Frame, true, key, binding)
		return
	end
	O.SetClickBindingWithCallback(key, function(...)
		return self:DoAction(...)
	end)
end

O.CreateCallbackObject = WowCallback
CyborgMMO.Core.Objects.RegisterFactory("callback", WowCallback)
