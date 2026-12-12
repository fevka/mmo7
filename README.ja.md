# MMO 7

[English](README.md) · [Türkçe](README.tr.md) · [Deutsch](README.de.md) · [Español](README.es.md) · [简体中文](README.zh.md) · **日本語**

> ⚠️ **動かなくなったマウス専用です。** MMO7 が動作しなくなった方（主に Windows 11）向けです。**元の Mad Catz ソフトウェアとドライバーが動作している場合は、インストールしないでください。** マウスのドライバーを置き換えるため、**自己責任**でご利用ください。保証はありません。

**Mad Catz M.M.O.7** マウス用のキー割り当てプログラム、ドライバーのセットアップ、WoW アドオンです。旧 Mad Catz ソフトウェアやドライバーは不要で、メモリ整合性をオンにした Windows 11 でも動作します。

![メインウィンドウ：図の上にマウスの全ボタン](docs/main.png)

![設定：プロファイルと自動プロファイル](docs/settings.png)

## 機能

- **Windows 標準の WinUSB ドライバーを使用します。** プログラムがマウスにインストールし（管理者の確認が 1 回）、削除もできます。削除するとマウスは通常のマウスに戻ります。
- **すべてのボタンを割り当て可能**で、3 つのモードそれぞれ別々に設定できます：キーボードショートカット、F13–F24、ホイール上/下、右サイドボタン。
- **プロファイル：** タスクトレイのアイコン、設定ウィンドウ、ショートカットキー、または右サイドボタン（小さな選択ウィンドウか、お気に入りを順に切り替え）で切り替えます。
- **自動プロファイル：** 指定したプログラムが前面に来ると、プロファイル（必要ならモードも）が自動で切り替わります。
- **既成プロファイル：** World of Warcraft、ファイナルファンタジー XIV、ギルドウォーズ 2、ディアブロ IV、パス・オブ・エグザイル 2 など、人気のゲームやプログラム向け。
- **プロファイルごとの DPI レベル。** 現在のレベルはマウスから直接読み取ります。
- **6 言語：** 英語、トルコ語、ドイツ語、スペイン語、簡体字中国語、日本語。インストーラーも同じ言語に対応しています。

## ダウンロード

[Releases](https://github.com/fevka/mmo7/releases) ページから `MMO7-Setup.exe` をダウンロードし、マウスを接続して実行します。WoW アドオンは同じリリースに zip で添付されています。

## フォルダー

| フォルダー | 内容 |
|---|---|
| `mmo7-rs/` | 本体プログラム（`mmo7.exe`）：WinUSB でマウスを読み取り、ボタンをキーボードショートカットに変換します。設定ウィンドウとトレイアイコン。 |
| `mmo7-setup/` | インストーラー（`MMO7-Setup.exe`）：Program Files へのインストール、デスクトップショートカットと Windows 起動時の自動起動オプション、アンインストール。 |
| `addon/Cyborg-MMO7-Reborn/` | WoW アドオン：呪文、マクロ、アイテムをマウスボタンに割り当てます。 |

## ビルド

先にプログラム、次にインストーラーをビルドします（プログラムはインストーラーに埋め込まれます）：

```powershell
cd mmo7-rs; cargo build --release
cd ..\mmo7-setup; cargo build --release
```

出力：`mmo7-setup\target\release\MMO7-Setup.exe`

テスト：

```powershell
cd mmo7-rs; cargo test --release
cd ..\mmo7-setup; $env:MMO7_SETUP_TEST = "1"; cargo test --release --target-dir target-test
```

`MMO7_SETUP_TEST` を設定すると、テスト用の exe が管理者権限なしで実行されます。

## アドオン

`addon/Cyborg-MMO7-Reborn` フォルダーを `World of Warcraft\_forever_\Interface\AddOns\` にコピーします。

このアドオンは Cyborg MMO7（元は Mad Catz Inc.、のちに Malaofu が保守）をもとにしており、GNU GPL v2 以降でライセンスされています。
