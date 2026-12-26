# QuestUTSync

[English](README.md) | 简体中文

> 本仓库包含中文界面本地化版本，界面文本已翻译为简体中文，CLI 参数、协议与原有功能保持不变。

独立运行的 **HTC Vive Ultimate Tracker** 管理器与免手动游玩空间同步工具，适用于 SteamVR 中采用由内向外（inside-out）追踪的 VR 头显（Meta Quest Pro、Quest 3/3S、Quest 2）。使用 Rust 编写，提供受 SpaceCalibrator 启发的桌面 UI 以及原生 SteamVR 仪表盘叠加层（Dashboard Overlay）。

**无需打开 HTC VIVE Hub 即可启动**：QuestUTSync 会以独立模式静默启动 `ViveTrackerServer.exe`，让你将**追踪器配对**到接收器（Dongle）的 1–5 号槽位、运行**免手动、语音引导的房间扫描**，并只需抬一次腿，即可在 **2 秒内完成游玩空间校准**。

---

## 功能亮点

- **静默独立后端（无需 HTC 应用）：** 自动检测并以内置独立模式静默启动 `ViveTrackerServer.exe`（不会出现 VIVE Hub 的 `VHConsole.exe` 窗口），并在退出时干净地关闭该进程。
- **免手动房间扫描（扫描房间 / `--scan`）：** 取代 HTC 的 `tracker_setup.exe` VR 追箭头向导。在桌面端或 VR 仪表盘中点击一次即可开始扫描（或使用 `--scan`），手持 1 个追踪器在房间中缓慢环视 360°（无需佩戴头显），跟随实时的 **8 扇区覆盖罗盘环** 以及逐渐升高的音频里程碑/警告提示；达到目标质量（`50–90%`）后，会自动保存地图并同步到所有追踪器。
- **内置接收器配对（配对追踪器 / `--pair`）：** 一键将新追踪器直接配对到 VIVE 无线接收器（自动选择下一个空闲槽位 `1–5`）；也可以选择指定的**接收器槽位（1–5）**，通过 `TrackerNamedPipe` 执行**配对槽位（Pair Slot）** / **取消配对（Unpair）**，无需 VIVE Hub。
- **两秒免手动游玩空间同步：** 站直 1 秒，然后抬起左腿（>10 cm）。4 自由度闭式解算器会计算偏航旋转与三维平移，并将所有追踪器瞬间对齐——无需画 8 字挥动控制器，也无需在头显上安装第 4 个追踪器。
- **支持 5 个以上追踪器与手部袖套（`SleeveJoyConVR` 桥接）：** 将左手/右手袖套追踪器（`[L]` / `[R]`）排除出 3 追踪器 FBT 解算器，使 5 个及以上 Vive Ultimate Tracker（腰部 + 左右脚 + 左右手）能够与可选的 `SleeveJoyConVR` 手部/Joy-Con 控制无缝协同校准。
- **受 SpaceCalibrator 启发的 UI（桌面 + VR 叠加层）：** 双列实时监视器，对比参考设备（Quest 头显）与目标设备（Vive Ultimate Trackers）；提供实时抬腿与房间扫描进度条，以及手动变换与偏移编辑器（`X/Y/Z`、`Yaw/Pitch/Roll` 微调 + 应用/重新加载/重置）。桌面端与 SteamVR 仪表盘内均可通过 `IVROverlay` 访问。
- **自动设置 SteamVR 追踪器角色：** 自动在 SteamVR 设置中分配 `TrackerRole_Waist`、`TrackerRole_LeftFoot` 和 `TrackerRole_RightFoot`，让 VRChat 全身追踪（FBT）立即识别。
- **原生 Rust 二进制：** 启动快、占用小，除 `openvr_api.dll` 外无运行时依赖。

---

## 环境要求

1. **VR 头显：** Meta Quest（Pro、3、3S、2），通过 Steam Link、Virtual Desktop 或 AirLink 连接到 PC。
2. **追踪器与运行时：** HTC Vive Ultimate Trackers + 无线接收器，并安装 VIVE Hub 运行时（提供 `ViveTrackerServer.exe`——你**不需要**打开 VIVE Hub 应用）。同步时保持 3 个 FBT 追踪器（腰部 + 双脚）处于活动状态；若有额外的手部追踪器，请标记 `[L]` / `[R]`。
3. **SteamVR：** 在 Windows 10/11 x64 上运行，用于游玩空间校准（即使 SteamVR 未运行，房间扫描与配对也可工作）。

---

## 使用方法

### 1. 配对并扫描房间（首次设置或光照环境变化时）
1. 插入 VIVE 无线接收器并启动 `tracker_setup_lite.exe`（或 `Run-QuestUTSync.bat`）。`服务器：独立模式` 状态会自动亮起。
2. *（仅配对新追踪器时）* 点击 **配对追踪器**（或选择槽位 `1–5` 后点击 **配对槽位**），然后长按追踪器的电源键，直到其 LED 闪烁蓝光。
3. 打开至少 1 个追踪器并点击 **扫描房间**（若尚未存储地图，则点击 **立即扫描房间**）。缓慢转动追踪器 360°（兼顾低处与高处），同时聆听逐渐升高的音频提示，直到扫描自动完成并将地图同步到所有追踪器。

### 2. 在 VR 中校准游玩空间（2 秒）
1. 启动 SteamVR，戴上头显，并确认 3 个 FBT 追踪器均正常追踪。（若使用 5 个追踪器并配有手部袖套，点击手部追踪器旁的 `[L]` / `[R]`，将其排除出 FBT。）
2. 在 VR 中：
   - **第 1 步：** 双脚着地、自然站直并目视前方，保持 1 秒。听到单声提示音，表示检测器已**就绪（Armed）**。
   - **第 2 步：** 将**左脚**向上抬起至少 10 cm（原地踏步动作）。听到双声提示音，表示游玩空间已**同步（Synced）**。
3. 所有追踪器会在 SteamVR 与 VRChat 中瞬间对齐到你的身体。如需微调，可使用 **编辑校准变换** 面板（桌面端或 SteamVR 仪表盘的 **QuestUTSync** 标签页）调整 `X/Y/Z` 或 `Yaw/Pitch/Roll`。

> **重要：** 必须抬**左脚**。追踪器本身无法区分左右，因此抬右脚也会被接受，但结果会旋转 180°。
>
> 如果听到的是长低音而非双声提示音，说明校准已发送，但 `ViveTrackerServer.exe` 未确认。请检查活动日志，并确认服务器状态胶囊为绿色。

---

## 命令行选项

| 选项 | 说明 |
|---|---|
| `--scan` | 静默启动 `ViveTrackerServer.exe`（如需要），执行一次免手动、语音引导的房间扫描，保存并同步地图后退出。 |
| `--pair` | 静默启动 `ViveTrackerServer.exe`（如需要），将下一个空闲接收器槽位（1–5）置于配对模式后退出。 |
| `--no-autolaunch` | 启动时不自动静默启动 `ViveTrackerServer.exe`。 |
| `--headless` | 以控制台模式运行，不打开 GUI 或 VR 叠加层。 |
| `--once` | 执行一次校准周期（无头模式）后终止。 |
| `--dry-run` | 仅计算校准变换，不写入命名管道。 |
| `--feet-back-cm <n>` | 将你的双脚置于头显后方 `n` cm 处（默认 `0`，范围 −30 到 30）。也可在 UI 中通过滑块实时调整。 |
| `--selftest` | 执行内部解算器、数据包与 OpenVR ABI 验证测试。 |
| `--help`, `-h` | 显示帮助界面。 |

---

## 从源码构建

前置条件：[Rust 工具链](https://rustup.rs/)（Windows x64）。

```powershell
# 克隆仓库
git clone https://github.com/pingpang4521-oss/QuestUTSync.git
cd QuestUTSync

# 运行测试并构建发布版二进制
cargo test
cargo build --release

# 运行验证测试
.\target\release\tracker_setup_lite.exe --selftest
```

分发时，请将 `lib\openvr_api.dll` 放在 `tracker_setup_lite.exe` 同级目录（或将 `lib\` 目录保留在其旁）。

---

## 技术细节

- **4 自由度闭式解算器：** 采用由内向外追踪的 VR 头显与 Vive Ultimate Trackers 都通过板载 IMU 与重力方向垂直对齐。校准求解 1 个旋转自由度（绕竖直轴的偏航角 $\theta$）和 3 个平移自由度（$X, Y, Z$）。
- **直接命名管道 IPC（`\\.\pipe\TrackerNamedPipe`）：** 直接与 `ViveTrackerServer.exe` 通信，用于空间校准（`0x1E` / `0x1F`）、房间地图创建与覆盖率/光照/速度遥测（`0x21` / `0x22` / `0x26` / `0x27` / `0x28` / `0x2C` / `0x30` / `0x34`）、追踪器枚举（`0x17`），以及接收器配对/取消配对（`0x1B` / `0x1C`，通过 `VSWNamedPipeService` 查询封装）。
- **进程别名：** 编译为 `tracker_setup_lite.exe`（若被重命名，会自动以该名称重新启动自身），以满足 `ViveTrackerServer.exe` 的命名管道进程身份校验。
- **OpenVR 集成：** 使用 `IVRSystem_022`、`IVRSettings_003` 与 `IVROverlay_027` 动态加载 `openvr_api.dll`（GUI 模式使用 `VRApplication_Overlay`，无头模式使用 `VRApplication_Background`），将共享的 `egui` 界面同时渲染到桌面窗口，以及提交给 SteamVR 仪表盘的离屏 OpenGL FBO。

---

## 许可证

依据 [MIT License](LICENSE) 分发。

`lib/openvr_api.dll` 是 Valve 的 OpenVR 运行时库，依据 BSD 3-Clause 许可证再分发（见 [lib/openvr_api.LICENSE.txt](lib/openvr_api.LICENSE.txt)）。
