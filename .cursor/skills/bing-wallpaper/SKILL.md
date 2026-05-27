---
name: bing-wallpaper
description: >-
  Develop and troubleshoot Bing Wallpaper Changer (Rust Windows wallpaper
  updater). Use when editing this repo, fixing wallpaper/API/Windows issues,
  building release exe, or when the user mentions Bing wallpaper, current/next
  preload, OKLab scoring, WIC/WinHTTP, or config.json.
---

# Bing Wallpaper Changer

## Quick orientation

- **Stack**: Rust + WinHTTP + WIC + Windows Registry/Crypto API + chrono/serde_json.
- **Entry**: `src/main.rs`（COM 初始化 + 日志）→ `app::BingWallpaperChanger::change_wallpaper()`（同步）。
- **Architecture**: 编排器 `src/app.rs` 通过 `src/ports.rs` 的 5 个 trait 依赖各域实现，默认实现位于 `catalog/` `store/` `desktop/` `vision/` `platform/` 子目录。
- **Release**: `target/release/bing-wallpaper-changer.exe`（无控制台，LTO/strip/opt-z，约 400KB 级）。

### Direct dependencies (4)

```
chrono, serde, serde_json, windows
```

勿随意加库；新能力优先走 `windows` crate 系统 API 或复用现有 `serde_json`。

## Build & verify

```powershell
cargo fmt
cargo test
cargo clippy --all-targets -- -D warnings
cargo build --release
.\target\release\bing-wallpaper-changer.exe
```

## Deploy

```powershell
.\scripts\deploy.ps1
```

部署到 `%LOCALAPPDATA%\Programs\BingWallpaperChanger\`，包含 exe、`config.json`（首次复制自 `config.example.json`）、`set-lockscreen-winrt.ps1`。

## Debugging checklist

1. Read `%APPDATA%\bing_wallpaper_changer.log` after a run.
2. Read `config.json` beside the exe — especially `api.markets` 和 `api_base_url`。
3. Confirm images dir has only `bing_wallpaper_temp.jpg` and `bing_wallpaper_next.jpg`.
4. Check today's cache: `%LOCALAPPDATA%\BingWallpaperChanger\cache\wallpapers_YYYY-MM-DD.json`.
5. API URL pattern: `{api_base_url}/{market}.json`.
6. WIC 失败：确认 `main` 已调用 `vision::init_com()`。
7. WinHTTP 超时/下载失败：查 `src/catalog/http.rs` 的 `set_timeouts`（各选项单独 `DWORD`）。
8. 锁屏未生效：先看日志里的 WinRT/HKCU/HKLM 三路结果；脚本路径 `paths::exe_dir().join("set-lockscreen-winrt.ps1")`。

## Common change map

| User request | Touch |
|--------------|-------|
| 换壁纸编排 / next 预加载 / 重试 | `src/app.rs` |
| 业务边界 trait（新增/调整接口） | `src/ports.rs` |
| 配置 / API 市场列表 | `src/config.rs`, `config.example.json`, `src/paths.rs` |
| API 抓取 / 市场聚合 / 日缓存 | `src/catalog/source.rs`, `src/catalog/cache.rs` |
| WinHTTP 客户端 / 超时 | `src/catalog/http.rs` |
| 候选并行下载 / 评分排序 | `src/store/candidate.rs` |
| current/next 原子写 + 升级 | `src/store/persist.rs`, `src/store/service.rs` |
| 桌面壁纸 / 样式 | `src/desktop/wallpaper.rs` |
| 锁屏多路回退 | `src/desktop/lock_screen.rs` |
| 深浅色评分 | `src/vision/scorer.rs` |
| JPEG 解码 | `src/vision/decode.rs` |
| 日出日落 / 城市 | `src/daylight.rs`, `src/config.rs` |
| 随机抽样 / 注册表 | `src/platform/random.rs`, `src/platform/registry.rs` |
| 日志 | `src/logging.rs`, `src/main.rs` |
| 契约/fake 测试 | `src/test_support.rs`, `src/app.rs` 内的 `mod tests` |

## Invariants (do not break)

- Competitive downloads stay in memory until final selection.
- Only two JPG files persist under `images/`.
- Upgrade-next path: wallpaper already set succeeds even if new next download fails.
- Do not add temp image files for race downloads.
- `api.markets` 日缓存与随机回退只使用配置中的市场列表。
- 编排器（`src/app.rs`）只依赖 `ports.rs` 中的 trait，不直接 use 具体实现类型。

## Size / dependency rules

- Windows-only; no cross-platform fallbacks.
- Prefer system APIs over new crates (WinHTTP, WIC, Registry, BCryptGenRandom).
- Do not hand-roll HTTP/TLS/JPEG/JSON parsers or date-time libraries.
- Config format is JSON only (`config.json`); no TOML.

## Reference

Full API fields, retry counts, Windows API mapping, and legacy Python notes: [reference.md](reference.md).
