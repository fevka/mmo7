--~ Warcraft Plugin for Cyborg MMO7
--~ Filename: Constants.lua
--~ Description: Shared constants for addon modules

CyborgMMO = CyborgMMO or {}

CyborgMMO.Constants = {
	RAT_BUTTONS = 15,
	RAT_LEGACY_BUTTONS = 13, -- 14/15 (fare 21/22) sonradan eklendi
	RAT_MODES = 3,
	RAT_SHIFT = 0,
	RANDOM_MOUNT_ID = 0xFFFFFFF,
	MEDIA_PATH = "Interface\\AddOns\\Cyborg-MMO7-Reborn\\Graphics\\",
}

-- Baglama indeksi: ilk 13 dugme eski yerinde (1..39) kalir ki kayitli tuslar kaymasin; 14/15 -> 40..45.
function CyborgMMO.Constants.BindingIndex(mode, button)
	local legacy = CyborgMMO.Constants.RAT_LEGACY_BUTTONS
	if button <= legacy then
		return (mode - 1) * legacy + button
	end
	local extra = CyborgMMO.Constants.RAT_BUTTONS - legacy
	return CyborgMMO.Constants.RAT_MODES * legacy + (mode - 1) * extra + (button - legacy)
end

CyborgMMO.Data = CyborgMMO.Data or {}
CyborgMMO.Core = CyborgMMO.Core or {}
