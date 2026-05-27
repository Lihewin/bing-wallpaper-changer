# Bing Wallpaper — 参考规格（Rust 实现）

实现细节以 `src/` 源码为准。

## 架构

| 能力 | 实现 |
|------|------|
| HTTPS 下载 | WinHTTP + Schannel（`src/catalog/http.rs`） |
| 市场聚合 + 日缓存 | `src/catalog/source.rs` + `src/catalog/cache.rs` |
| 候选并行下载 + 评分 | `src/store/candidate.rs`（`std::thread`，最多 4 路） |
| current/next 落盘 | `src/store/persist.rs` + `src/store/service.rs` |
| 桌面/锁屏 | `src/desktop/wallpaper.rs` + `src/desktop/lock_screen.rs` + `src/desktop/service.rs` |
| JPEG 解码 | WIC（`src/vision/decode.rs`） |
| 模式评分 | OKLab + legacy fallback（`src/vision/scorer.rs`） |
| 注册表 | `src/platform/registry.rs` → `Win32_System_Registry` |
| 随机抽样 | `src/platform/random.rs` → `BCryptGenRandom` |
| 日照 | `src/daylight.rs`（NOAA 公式） |
| 日志 | `src/logging.rs` → 追加 `%APPDATA%\bing_wallpaper_changer.log` |
| 路径 | `src/paths.rs` → `LOCALAPPDATA` / `APPDATA` 环境变量 |
| 编排 | `src/app.rs`（泛型 `BingWallpaperChanger<C, S, D, L>` 依赖 `src/ports.rs` 的 trait） |

**直接依赖**：`chrono`、`serde`、`serde_json`、`windows`。

## Ports（业务边界 trait）

`src/ports.rs` 暴露 5 个 trait，编排器只依赖它们：

| Trait | 默认实现 | 职责 |
|-------|---------|------|
| `WallpaperCatalog` | `catalog::BingCatalog` | 拉取壁纸元数据（市场 API + 日缓存） |
| `ImageFetcher` | `catalog::HttpClient` | 按 URL 取原始字节 |
| `WallpaperStore` | `store::ImageStore` | current/next 文件状态机 |
| `DesktopWallpaper` | `desktop::DesktopService` | 桌面 + 可选锁屏 |
| `DaylightProvider` | `daylight::DaylightService` | 昼夜窗口判断 |

## 配置

- **路径**: 与 `bing-wallpaper-changer.exe` 同目录的 `config.json`（`paths::config_file_path()`）
- **示例**: 仓库根目录 `config.example.json`
- **格式**: JSON only；不读取 `config.toml`，无自动迁移
- **默认市场**: 全部 13 个（`config::default_markets()`）；`markets` 省略或 `[]` 时回退为全开
- **首次运行**: 缺失则写入默认 `config.json`（含全部市场）

## API

- **Base**: `api.api_base_url`（默认 `https://bing.npanuhin.me`）
- **Endpoint**: `{base}/{market}.json`（`market` 来自 `api.markets`）
- **必需字段**: `url`, `date`（其余字段 `serde(default)`）
- **缓存**: 每日 `wallpapers_{YYYY-MM-DD}.json`；`aggregate_cache_from_all_markets = true` 时遍历配置的全部市场聚合
- **解析**: 走 `serde_json::from_slice::<Vec<WallpaperInfo>>`，不再手撸字段

## 重试（均可配置）

| 场景 | 配置项 | 默认 |
|------|--------|------|
| 单市场 HTTP | `api.retry_total` + `retry_backoff_factor` | 7 / 1.0 |
| 获取壁纸列表轮数 | `api.max_market_attempts` | 5 |
| 列表轮间隔（秒） | `api.market_retry_interval_secs` | 1 |

## 图片

- 最小分辨率：`image.min_width` × `image.min_height`（默认 1027×768）
- 并行候选：最多 4 张，全部完成后评分；单次 WIC 解码同时做分辨率校验
- 文件名：`bing_wallpaper_temp.jpg`（current）、`bing_wallpaper_next.jpg`（next）
- 候选不落盘；仅选中字节写入上述两文件（原子 `*.jpg.tmp` + rename）

## 日夜与评分

- 位置：`location.latitude` / `longitude` / `timezone_hours`（默认东八区基准 30°N / 120°E）
- 白天 → `light_score`；夜间 → `dark_score`
- OKLab 感知评分 + legacy fallback（异常自动降级）
- `DaylightWindow::preferred_mode()` 给出当前模式

## Windows 壁纸

- 桌面：`SystemParametersInfoW(SPI_SETDESKWALLPAPER)` + HKCU `Control Panel\Desktop`
- 样式：`wallpaper.style` → fill / fit / stretch / tile / center / span
- 锁屏：`wallpaper.set_lock_screen`；WinRT → HKCU → HKLM CSP 回退链；路径需去掉 `\\?\` 前缀
- 锁屏副本：`%LOCALAPPDATA%\BingWallpaperChanger\lockscreen.jpg`
- WinRT 锁屏脚本：`scripts/set-lockscreen-winrt.ps1`（部署时随 exe 复制；缺失时 fallback 到内联脚本）

## Release 构建

```toml
[profile.release]
lto = true
codegen-units = 1
strip = true
opt-level = "z"
panic = "abort"
```
