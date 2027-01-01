# MMO 7

[English](README.md) · **Türkçe** · [Deutsch](README.de.md) · [Español](README.es.md) · [简体中文](README.zh.md) · [日本語](README.ja.md)

> ⚠️ **Yalnızca artık çalışmayan fareler için.** Bu program, MMO7'si çalışmayı bırakanlar içindir (çoğunlukla Windows 11'de). **Orijinal Mad Catz yazılımı ve sürücüsü sende çalışıyorsa bunu kurma.** Farenin sürücüsünü değiştirir; kullanım **tamamen kendi sorumluluğundadır**, hiçbir garanti yoktur.

**Mad Catz M.M.O.7** faresi için tuş atama programı, sürücü kurulumu ve WoW eklentisi. Eski Mad Catz yazılımı ya da sürücüsü gerekmez; Windows 11'de Bellek Bütünlüğü açıkken de çalışır.

![Ana pencere: farenin bütün tuşları çizim üzerinde](docs/main.png)

![Ayarlar: profiller ve otomatik profil](docs/settings.png)

## Özellikler

- **Windows'un kendi WinUSB sürücüsünü kullanır.** Program bunu fareye kendisi kurar (bir kez yönetici izni) ve geri kaldırabilir; fare yeniden normal fare olur.
- **Her tuş atanabilir**, 3 modun her birinde ayrı ayrı: klavye kısayolları, F13–F24, tekerlek yukarı/aşağı ve sağ yan tuş.
- **Makrolar:** süreli tuş basışları, fare tıklamaları, saniyeyle beklemeler ve yazı. Klavyeden kaydet ya da adım adım oluştur; belirli sayıda çalıştır, basılı tutarken tekrarla ya da bas başlat / bas durdur.
- **Hassas nişan (sniper):** 13 numaralı tuşu basılı tutunca imleç yavaşlar; oranı her profil için ayrı seçersin.
- **Profiller:** tepsi simgesinden, ayar penceresinden, kısayol tuşuyla ya da sağ yan tuşla (küçük seçme penceresi ya da favoriler arasında gezme) değiştirilir.
- **Otomatik profil:** belirli bir program öne gelince profil (istenirse mod da) kendiliğinden değişir.
- **Hazır profiller:** World of Warcraft, Final Fantasy XIV, Guild Wars 2, Diablo IV, Path of Exile 2 gibi popüler oyun ve programlar için.
- **Profile göre DPI kademesi.** O anki kademe doğrudan fareden okunur.
- **6 dil:** İngilizce, Türkçe, Almanca, İspanyolca, Basitleştirilmiş Çince ve Japonca. Kurulum da aynı dilleri kullanır.

**Bilinen sınır:** imleci program oynatır; Windows, kilit ekranında ve yönetici izni sorusunda program girdisini engeller. Orada klavyeyi (ya da başka bir fareyi) kullan.

## İndirme

`MMO7-Setup.exe`'yi [Releases](https://github.com/fevka/mmo7/releases) sayfasından indir, fareyi tak ve çalıştır. WoW eklentisi aynı sürüme zip olarak eklidir.

## Klasörler

| Klasör | İçerik |
|---|---|
| `mmo7-rs/` | Asıl program (`mmo7.exe`): fareyi WinUSB ile okur, tuşları klavye kısayoluna çevirir, ayar penceresi ve tepsi simgesi. |
| `mmo7-setup/` | Kurulum programı (`MMO7-Setup.exe`): Program Files'a kurar, masaüstü kısayolu ve açılışta başlatma seçenekleri, kaldırma. |
| `addon/Cyborg-MMO7-Reborn/` | WoW eklentisi: fare tuşlarına büyü, makro ve eşya atanır. |

## Derleme

Önce program, sonra kurulum (program kurulumun içine gömülür):

```powershell
cd mmo7-rs; cargo build --release
cd ..\mmo7-setup; cargo build --release
```

Çıktı: `mmo7-setup\target\release\MMO7-Setup.exe`

Testler:

```powershell
cd mmo7-rs; cargo test --release
cd ..\mmo7-setup; $env:MMO7_SETUP_TEST = "1"; cargo test --release --target-dir target-test
```

`MMO7_SETUP_TEST`, test exe'sinin yönetici izni istemeden çalışması için gerekli.

## Eklenti

`addon/Cyborg-MMO7-Reborn` klasörünü `World of Warcraft\_forever_\Interface\AddOns\` içine kopyala.

## Lisans

Program ve kurulum [GNU GPL v3](LICENSE) ya da sonrası ile, eklenti [GNU GPL v2](addon/Cyborg-MMO7-Reborn/LICENSE) ya da sonrası ile lisanslıdır.
