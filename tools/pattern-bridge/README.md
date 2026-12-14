# Nightreign Pattern Bridge（随悬浮工具分发的插件源码副本）

这是 `HiddenCirno/NRTools` 仓库中 `pattern-bridge/` 插件的**对应源码副本**，
随悬浮工具的 AGPL-3.0-only 源码一起分发，版本 **0.3.0**。

上游（权威版本）：

```text
https://github.com/HiddenCirno/NRTools/tree/main/pattern-bridge
```

对应上游提交：`76b0796`（`pattern-bridge: split pattern and game channels`）。

本目录只包含源码、构建配置和部署文本文件；编译后的 DLL / ZIP 仍由 NRTools
仓库的 `pattern-bridge/plugin/dist/` 发布：

```text
NightreignPatternBridge.dll
NightreignPatternBridge-mod.zip
```

DLL SHA-256（0.3.0）：

```text
d4789cff83ddc9b394b62ee2dc700d7f8d9afafb5a159c4f75a0e8c5fee5c489
```

## 目录

```text
tools/pattern-bridge/
├── plugin/           Rust cdylib 源码与 Cargo 配置
├── deploy/           PatternBridge.ini / eldennr-mod.json
├── docs/             协议、基米日志与悬浮工具集成说明
├── data/             combo_to_boss.csv（基米组合对照）
└── LICENSE           AGPL-3.0-only
```

## 构建

需要 Rust stable（Windows GNU 或 MSVC 目标均可）与 mingw-w64 工具链：

```bash
export PATH="/c/Users/HiddenSummer/scoop/apps/mingw/current/bin:$PATH"
export CARGO_TARGET_DIR="C:/nrg"
cd tools/pattern-bridge/plugin
cargo +stable-x86_64-pc-windows-gnu build --release --offline
cp "$CARGO_TARGET_DIR/release/nightreign_pattern_bridge.dll" \
   NightreignPatternBridge.dll
```

## 运行方式

插件只做两件事：

- `/api/pattern`：读取基米 MMV219 日志，变化时发送，5 秒保活；
- `/api/game`：读取基米 DamageMeter 日志，1 秒发送暂停状态。

两个通道互相隔离，不读取游戏内存，不安装 D3D Hook，不监听端口。
悬浮工具侧对应实现见
[`src/nightreign_overlay/plugins/map_detect/bridge.py`](../../src/nightreign_overlay/plugins/map_detect/bridge.py)。

协议细节见 [docs/protocol.md](docs/protocol.md)，基米日志位置见
[docs/kimi-pattern.md](docs/kimi-pattern.md)。

## 许可

本目录与悬浮工具主体一样，按 **AGPL-3.0-only** 分发。修改和再分发时请保留
本说明、上游地址、许可证文本，并提供对应源码。
