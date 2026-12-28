# A980 驱动中心（a980-cpui）

[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
[![Platform](https://img.shields.io/badge/platform-Windows%2010%2F11%20x64-0078d4.svg)](#下载安装)
[![Rust](https://img.shields.io/badge/rust-1.89%2B-orange.svg)](Cargo.toml)

达尔优 A980 系列鼠标（VID `0x260D`，实测 PID `0x1045`）的 Windows **单文件用户态**驱动控制中心：
Rust + [CPUI 0.4.3](https://cpui.io) 纯 CPU 渲染界面，无 WebView / 无 GPU / 无内核驱动，单 exe 约 6.7 MB。

## 下载安装

前往 **[Releases](https://github.com/SapphireRapids/a980-driver/releases/latest)** 下载 `A980-Driver-Setup-1.0.0.exe`（约 4.1 MB），双击安装：

- 启动时选择 **为所有用户安装**（`C:\Program Files\A980 Driver Center`，需管理员）或 **仅为当前用户安装**（`%LOCALAPPDATA%\Programs\A980 Driver Center`）。
- 两种模式都会出现在 Windows「设置 → 应用 → 已安装的应用」，可正常卸载；卸载时会连同 `%APPDATA%\a980-driver`（设置与上次接口记录）和开机自启项一起清除。
- 安装包**未做代码签名**，首次运行 SmartScreen 会提示未知发布者，选择「更多信息 → 仍要运行」即可。
- 也可直接下载单文件 exe 运行（静态 CRT，不依赖 VC++ 运行库）。

## 功能

- **概览**：固件/硬件/SN、传感器量程与步进、当前 DPI/回报率/配置档、电量（有线显示无电池）、使用中的接口，以及 15 个按键当前功能。
- **性能**：回报率 125–8000 Hz、5 档 DPI（X/Y 联动或独立、切换当前档、整表写入并回读）。
- **按键**：15 键功能分配（禁用/鼠标键/双击/滚轮/多媒体/宏/DPI±/切档/狙击/灯效切换/Win 锁/恢复出厂），写完读回确认。
- **宏**：设备宏列表 + 实验性步骤编辑器（键盘/鼠标/滚轮/延迟，增删上下移），写入前备份、失败回滚。
- **灯效**：灯区、灯效、速度、亮度、多色列表，作用于当前配置档。
- **屏幕**：LCD 语言（已验证）、亮度（固件 1.2.1 不支持，实验性）、TFT 图片/GIF 上传（协议未确认，仅预览占位）。
- **配置档**：6 档列表与切换（带确认）。
- **设置**：外观（系统/浅色/深色）、界面语言（系统/简体中文/English）、开机自启、关闭按钮行为（每次询问/最小化到托盘/完全退出）、通知、实验性写入开关、恢复出厂。
- **诊断**：接口信息、虚拟化日志、复制日志、重新探测接口。
- **系统集成**：原生标题栏/圆角/阴影、托盘常驻、单实例、`%APPDATA%\a980-driver` 持久化；点 X 首次弹窗询问「最小化到托盘 / 完全退出」并可记住选择。

## 截图

| | |
|---|---|
| ![概览](docs/screens/01-overview-light.png) 概览（浅色） | ![性能](docs/screens/02-performance-light.png) 性能（浅色） |
| ![按键](docs/screens/03-buttons-light.png) 按键（浅色） | ![宏](docs/screens/04-macros-light.png) 宏（浅色） |
| ![灯效](docs/screens/05-lighting-light.png) 灯效（浅色） | ![关闭提示](docs/screens/10-close-prompt-dark.png) 关闭提示（深色） |

完整 20 张（9 页 + 关闭提示 × 中英 × 深浅）见 [`docs/screens/`](docs/screens/)。

## 结构

```
a980-cpui/
  Cargo.toml                  workspace
  crates/a980-core/           协议核（无 UI 依赖）
    tg.rs                     65 字节 HID Feature Report 帧格式、收发（GET 重试 3 次、SET 不重试）、分包读写
    hid.rs                    枚举 A980 系列白名单接口、按经验排序、getFw 探活、记住上次接口
    proto.rs                  已验证命令的读写封装 + read_all 全量快照
    experiment.rs             实验性写入（宏创建/命名/数据/删除；编解码事件流）
    model.rs                  Snapshot 等 serde 结构
    tables.rs                 回报率、按键功能码、灯效编号、多媒体键、位移取整
  crates/a980-probe/          命令行探针（--verify / --scan / --do / --macro-*）
  crates/a980-app/            CPUI 界面（单 exe `a980-driver.exe`）
    src/state.rs              App 实现、草稿状态、worker 事件接入、托盘/单实例/通知
    src/worker.rs             后台 HID 线程：写→读回→比对、自动重连、宏读写
    src/pages/*.rs            9 个页面
    src/i18n/{zh-CN,en-US}.ftl 全部界面文案
  installer/                  安装包脚本（Inno Setup）与图标
    a980-driver.iss           双模式安装脚本
    a980.ico                  程序图标
  scripts/                    验收脚本（见「验收」）
  docs/screens/               离屏渲染截图（20 张）
  docs/verification/          最近一次真机验收的 JSON 结果
  .cargo/config.toml          静态 CRT（+crt-static）
```

## 构建

```bash
cargo test --workspace
cargo build --release        # target/release/a980-driver.exe（约 6.7 MB）
```

要求 Rust ≥ 1.89（edition 2021，MSVC 工具链）。工程内 `.cargo/config.toml` 打开了
`target-feature=+crt-static`：exe 静态链接 MSVC CRT，不再依赖 `VCRUNTIME140.dll`，
干净 Windows 10/11 可直接运行。

## 安装包（Inno Setup）

```bash
# 生成图标（可选，仓库里已带 installer/a980.ico）
target/release/a980-driver.exe --write-icon installer/a980.ico
# 编译安装包（需要 Inno Setup 6.5+ 与 Languages\ChineseSimplified.isl）
ISCC.exe installer/a980-driver.iss
# 产物：out/installer/A980-Driver-Setup-1.0.0.exe（单文件，约 4.1 MB）
```

安装包特性：
- **双模式安装**：启动时弹「为所有用户安装 / 仅为当前用户安装」选择框（`PrivilegesRequired=lowest` +
  `PrivilegesRequiredOverridesAllowed=dialog commandline`）；也支持 `/ALLUSERS`、`/CURRENTUSER`。
  - 所有用户 → `C:\Program Files\A980 Driver Center`，卸载入口写 HKLM；
  - 当前用户 → `%LOCALAPPDATA%\Programs\A980 Driver Center`，卸载入口写 HKCU；
  - 两种模式都会出现在 Windows「设置 → 应用 → 已安装的应用」，可卸载。
- 开始菜单快捷方式默认创建，桌面快捷方式可选（默认勾选）。
- 安装/卸载前自动结束正在运行的 `a980-driver.exe`。
- 卸载时删除 `%APPDATA%\a980-driver`（设置 + 上次接口记录）与 `HKCU\...\Run\A980Driver` 自启值。
- 未做代码签名：首次运行 SmartScreen 会提示未知发布者。

## 命令行开关

```
a980-driver                        打开主窗口
a980-driver --tray                 只驻留托盘（开机自启用）
a980-driver --print-snapshot       连接设备并打印 JSON 快照（验收用）
a980-driver --render-pages <dir> [--lang zh|en] [--dark]   离屏渲染页面 PNG
a980-driver --set-autostart on|off 写/删 HKCU\...\Run\A980Driver
a980-driver --write-icon <file.ico> 写出程序图标（安装包用）
a980-driver --version
```

## 验收

在仓库根执行（先 `cargo build --release`）：

| 脚本 | 检查 | 最近结果 |
|---|---|---|
| `scripts/a980-probe-verify.ps1` | `a980-probe --verify` 真机把读到的值原样写回再读回比对 | **21 项 0 失败 0 跳过**（`docs/verification/probe-verify.json`） |
| `scripts/a980-accept.ps1` | exe ≤ 8 MB、空闲 WorkingSet ≤ 40 MB、空闲 CPU ≈ 0、单实例转发、自启注册表往返、窗口标题 | passed（`docs/verification/acceptance.json`） |
| `scripts/a980-close-test.ps1` | `close_action` 三态：ask 弹窗拦住 / tray 隐藏窗口 / quit 退出 | passed（`docs/verification/close-test.json`） |
| `scripts/a980-installer-test.ps1` | 当前用户与所有用户两种模式静默安装→运行→卸载端到端（目录、快捷方式、Uninstall 键、AppData、自启值） | passed（`docs/verification/installer-test.json`） |

另外实测：回报率 1000→500→1000 Hz 写后读回一致；宏写入（`--macro-set 1 "ZC-Test" "0404000A04"`）写后读回一致、删除确认不在列表。

## 协议要点

- 帧：`[0]reportId(0) [1]status [2]size [3]class [4]cmd [5]profile [6]0 [7..]payload`，应答 payload 从 byte 7 起；
  成功判定 `status & 0xF == 2`，`0x03` 参数错、`0x05` 不支持、`0xAA` 还没数据。
- 写命令 payload 前多垫一个 0（`00 k 00 code data×5`、`00 usb rate`、`00 rg` 等）；分包读写
  `multi_get/multi_set` 也要垫 0（`00 id total off ...`），少了会读回全 0。
- DPI 写的是 5 档整表（`sensor 00 count stage (x y)×5`）；灯效/DPI 按当前活动配置档存；
  按键写完最多读 3 次、连续两次一致才算数。
- 固件 1.2.1 不支持：LCD 亮度（0x05）、电池（有线空包）、profile 写 `0x84`、flash 类（0x05）→
  TFT 屏幕图片/GIF 上传协议未确认，界面标「实验性」仅预览。

## 免责与边界

- 仅 PID `0x1045` 在本机真机实测；`0x1129/0x1130/0x1131/0x1148` 仅做枚举白名单并标「未实测」。
- 同一时刻只能有一个进程访问鼠标（不要与官方驱动、探针同时开）。
- 写入均带读回校验；实验性写入在设置里默认关闭，且写前备份、失败回滚。
- 本项目为非官方社区作品，与达尔优（DAREU）无关；「DAREU」「A980」为其各自权利人的商标。

## License

[MIT](LICENSE) © 2026 SapphireRapids
