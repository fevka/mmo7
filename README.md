# MMO 7

Mad Catz M.M.O. 7 faresi için sürücü, tuş atama programı ve WoW eklentisi.

| Klasör | İçerik |
|---|---|
| `mmo7-rs/` | Asıl program (`mmo7.exe`): fareyi WinUSB ile okur, tuşları klavye kısayoluna çevirir, ayar penceresi ve tepsi simgesi. |
| `mmo7-setup/` | Kurulum programı (`MMO7-Kurulum.exe`): Program Files'a kurar, kısayol ve açılışta başlatma seçenekleri, kaldırma. |
| `addon/Cyborg-MMO7-Reborn/` | WoW eklentisi: fare tuşlarına büyü, makro ve eşya atanır. |

## Derleme

Önce program, sonra kurulum (program kurulumun içine gömülür):

```powershell
cd mmo7-rs; cargo build --release
cd ..\mmo7-setup; cargo build --release
```

Çıktı: `mmo7-setup\target\release\MMO7-Kurulum.exe`

Testler:

```powershell
cd mmo7-rs; cargo test --release
cd ..\mmo7-setup; $env:MMO7_SETUP_TEST = "1"; cargo test --release --target-dir target-test
```

`MMO7_SETUP_TEST`, test exe'sinin yönetici izni istemeden çalışması için gerekli.

## Eklenti

`addon/Cyborg-MMO7-Reborn` klasörünü `World of Warcraft\_forever_\Interface\AddOns\` içine kopyala.
