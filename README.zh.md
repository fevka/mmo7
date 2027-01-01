# MMO 7

[English](README.md) · [Türkçe](README.tr.md) · [Deutsch](README.de.md) · [Español](README.es.md) · **简体中文** · [日本語](README.ja.md)

> ⚠️ **仅适用于已无法正常使用的鼠标。** 本程序面向 MMO7 已无法工作的用户（主要是 Windows 11）。**如果原版 Mad Catz 软件和驱动在你的电脑上仍能正常工作，请不要安装。** 它会替换鼠标的驱动；使用风险**由你自行承担**，不提供任何保证。

适用于 **Mad Catz M.M.O.7** 鼠标的按键管理程序、驱动安装和魔兽世界插件。不需要旧的 Mad Catz 软件或驱动，在开启了内存完整性的 Windows 11 上也能使用。

![主窗口：图中显示鼠标的所有按键](docs/main.png)

![设置：配置文件和自动配置文件](docs/settings.png)

## 功能

- **使用 Windows 自带的 WinUSB 驱动。** 程序会为鼠标安装它（需要一次管理员许可），也可以再将其移除，鼠标随即恢复为普通鼠标。
- **每个按键都可以重新分配**，3 个模式各自独立：键盘快捷键、F13–F24、滚轮上/下以及右侧键。
- **宏：**可设置按住时长的按键、鼠标点击、以秒为单位的等待和文字。可从键盘录制或逐步创建；可播放指定次数、按住时重复，或按一下开始、再按停止。
- **精准瞄准（狙击）：**按住 13 号键可让指针减速，每个配置文件可单独设置比例。
- **配置文件：** 可通过托盘图标、设置窗口、快捷键或右侧键（小型选择窗口或在收藏间切换）切换。
- **自动配置文件：** 指定的程序切到前台时，配置文件（可选也包括模式）会自动切换。
- **现成的配置文件**，适用于常见游戏和程序，包括魔兽世界、最终幻想 XIV、激战 2、暗黑破坏神 IV 和流放之路 2。
- **每个配置文件的 DPI 档位。** 当前档位直接从鼠标读取。
- **6 种语言：** 英语、土耳其语、德语、西班牙语、简体中文和日语。安装程序使用相同的语言。

**已知限制：**指针由本程序移动，而 Windows 会在锁屏界面和管理员权限提示中阻止程序输入。请在这些界面使用键盘（或另一只鼠标）。

## 下载

从 [Releases](https://github.com/fevka/mmo7/releases) 页面下载 `MMO7-Setup.exe`，连接鼠标后运行。魔兽世界插件以 zip 形式附在同一版本中。

## 文件夹

| 文件夹 | 内容 |
|---|---|
| `mmo7-rs/` | 主程序（`mmo7.exe`）：通过 WinUSB 读取鼠标，将按键转换为键盘快捷键，包含设置窗口和托盘图标。 |
| `mmo7-setup/` | 安装程序（`MMO7-Setup.exe`）：安装到 Program Files，提供桌面快捷方式和开机启动选项，以及卸载。 |
| `addon/Cyborg-MMO7-Reborn/` | 魔兽世界插件：将法术、宏和物品分配到鼠标按键。 |

## 构建

先构建程序，再构建安装程序（程序会嵌入安装程序中）：

```powershell
cd mmo7-rs; cargo build --release
cd ..\mmo7-setup; cargo build --release
```

输出：`mmo7-setup\target\release\MMO7-Setup.exe`

测试：

```powershell
cd mmo7-rs; cargo test --release
cd ..\mmo7-setup; $env:MMO7_SETUP_TEST = "1"; cargo test --release --target-dir target-test
```

`MMO7_SETUP_TEST` 让测试程序无需管理员权限即可运行。

## 插件

将 `addon/Cyborg-MMO7-Reborn` 文件夹复制到 `World of Warcraft\_forever_\Interface\AddOns\`。

## 许可证

程序和安装程序采用 [GNU GPL v3](LICENSE) 或更高版本许可，插件采用 [GNU GPL v2](addon/Cyborg-MMO7-Reborn/LICENSE) 或更高版本许可。
