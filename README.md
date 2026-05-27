# Bing Wallpaper Changer

> Windows 静默壁纸自动更换工具（Rust 2.0）。从 Bing 壁纸 API 拉取图片，按日出日落与感知色彩评分选图，设置桌面与锁屏壁纸。

[![Platform](https://img.shields.io/badge/platform-Windows%2010%2F11-blue)]()
[![Rust](https://img.shields.io/badge/rust-2021-orange)]()

## 平台支持

**仅支持 Windows 10/11**。整个项目深度依赖 Windows 系统 API（WinHTTP、WIC、注册表、`SystemParametersInfoW`、WinRT 锁屏），不提供也不计划提供 Linux / macOS 移植。

## 构建与运行

```powershell
cargo build --release
.\target\release\bing-wallpaper-changer.exe
```

Release 构建为无控制台窗口；日志写入 `%APPDATA%\bing_wallpaper_changer.log`。

## 配置文件

| 项 | 路径 |
|----|------|
| 运行时配置 | 与 `bing-wallpaper-changer.exe` **同目录**的 `config.json` |
| 仓库示例 | [config.example.json](config.example.json) |

首次运行若 exe 同目录不存在 `config.json`，程序会自动创建**包含全部 13 个市场**的默认配置（默认坐标为东八区基准 30°N / 120°E）。

### 推荐部署（任务计划）

```powershell
.\scripts\deploy.ps1
```

脚本将 exe、`config.json`（来自 `config.example.json`）和 `set-lockscreen-winrt.ps1` 复制到 `%LOCALAPPDATA%\Programs\BingWallpaperChanger\`。任务计划指向 `$install\bing-wallpaper-changer.exe`，并选择**仅当用户登录时**运行。

### `api` 段（可自定义市场）

```json
{
  "api": {
    "api_base_url": "https://bing.npanuhin.me",
    "markets": ["CN/zh", "US/en", "JP/ja"]
  }
}
```

删减 `markets` 子集；省略或留空则启用全部 13 市场。完整字段说明见 `config.example.json`。

### 其他可配置项

- `location`：纬度、经度、时区（用于计算日出日落）
- `image`：最小分辨率
- `wallpaper`：显示样式、`set_lock_screen`

## 数据目录

| 用途 | 路径 |
|------|------|
| 当前 / 下一张壁纸 | `%LOCALAPPDATA%\BingWallpaperChanger\images\` |
| 每日 API 缓存 | `%LOCALAPPDATA%\BingWallpaperChanger\cache\` |
| 运行日志 | `%APPDATA%\bing_wallpaper_changer.log` |

硬盘仅保留 `bing_wallpaper_temp.jpg`（current）与 `bing_wallpaper_next.jpg`（next）；竞争下载候选仅在内存中处理。

## 项目结构

```text
src/                 # Rust 源码（catalog / store / desktop / vision / platform）
tests/               # 集成测试
config.example.json  # 配置示例
scripts/             # 部署脚本
.cursor/             # Cursor rules 与 skills
```

## 开发

```powershell
cargo fmt
cargo test
cargo clippy --all-targets -- -D warnings
```

更完整的架构与约定见 `.cursor/skills/bing-wallpaper/` 与 `.cursor/rules/`。

## 致谢

- 壁纸数据来自 [**bing.npanuhin.me**](https://bing.npanuhin.me/) —— 由 [npanuhin](https://github.com/npanuhin) 维护的免费 Bing Daily Wallpapers API。本项目默认即使用该镜像作为 `api_base_url`，向作者表示衷心感谢 🙏

## 许可

仅供个人玩具用途，无任何保证。
