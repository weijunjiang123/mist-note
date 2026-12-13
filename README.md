# 雾笺 Mist

[![Desktop](https://github.com/weijunjiang123/mist-note/actions/workflows/desktop.yml/badge.svg)](https://github.com/weijunjiang123/mist-note/actions/workflows/desktop.yml)
[![License MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

A compact, local-first desktop notepad with tasks, reminders and a floating capsule. Built with Rust, egui and SQLite. The interface is in Simplified Chinese.

[下载最新版本](https://github.com/weijunjiang123/mist-note/releases/latest) · [更新记录](CHANGELOG.md) · [参与开发](CONTRIBUTING.md)


用 Rust 和 eframe 编写的中文桌面便签。所有记录仅保存在本机，不需要账号。首次打开是空清单。

| 浅色模式 | 深色模式 |
| --- | --- |
| ![浅色清单](docs/light.png) | ![深色清单](docs/dark.png) |
| ![桌面胶囊](docs/capsule-light.png) | ![深色胶囊](docs/capsule-dark.png) |

## 运行

在 Releases 中按平台下载对应压缩包。可用 `sha256sum`、macOS 的 `shasum -a 256` 或 PowerShell 的 `Get-FileHash` 对照 SHA256SUMS 核对文件。

- Windows 10/11 x64 解压后运行 mist-note.exe。此版本未经代码签名。
- Linux x86_64 需要 glibc 2.39 或更新版本、可用的 OpenGL 驱动和中文字体。推荐安装 Noto Sans CJK。解压后执行 `chmod +x mist-note && ./mist-note`。窗口置顶、拖动和透明圆角的效果取决于窗口管理器。部分 Wayland 桌面会忽略置顶请求。
- macOS Apple Silicon 可下载 Mist-macos-arm64.zip，解压后将 Mist.app 拖入“应用程序”。应用仅做临时签名，未经 Apple 公证。若要自行构建，请下载源码包。先安装 [Rust](https://rustup.rs/) 1.90 或更新版本和 Xcode 命令行工具（可运行 `xcode-select --install`）。在解压后的 Mist 目录运行 `bash Build-Mac.command`，或双击该脚本。首次构建需要联网下载依赖。脚本构建当前机器架构的 dist/Mist.app，进行本地临时签名并打开。可以把 app 拖到“应用程序”。
- 其他平台从源码构建可执行文件时，在 Mist 目录运行 `cargo build --locked --release`。运行测试用 `cargo test --locked`。Windows 本机构建推荐 MSVC 工具链和 Visual Studio C++ Build Tools。

## 每日完成时间轴

在主清单点「时间轴」，选择一周中的任意一天。短柱表示当天完成数量，悬停可看具体数目。左右箭头切换周，「今天」返回当前日期。点击时间线中的记录可查看全文。「复制清单」会把日期、时间、标签和完整正文复制到剪贴板，方便整理日报。

| 浅色 | 深色 |
| --- | --- |
| ![按天回看](docs/timeline-light.png) | ![深色时间轴](docs/timeline-dark.png) |

按电脑当前时区分日，从周一开始。只展示仍处于完成状态的待办，随记和回收站不计入。恢复为未完成会清除完成时间，再次完成按新时间展示。旧版已完成但没有时间戳的任务单独列入「日期未知」，不计入某天的数据。

## 本地 MCP

先启动一次新版 Mist 初始化 SQLite。将发行包放在固定位置，桌面端和 MCP 进程使用同一个系统账户。使用支持 stdio 的客户端，以子进程方式启动 mist-mcp。桌面应用退出后仍可访问数据库。服务不监听网络端口，不需要 API Key。

默认只读。以下示例启用写入，若只需查询请删除 args 或改成空数组。请按实际安装位置修改绝对路径。

**Windows 示例**

```json
{
  "mcpServers": {
    "mist": {
      "command": "C:\\Apps\\Mist\\mist-mcp.exe",
      "args": ["--allow-write"]
    }
  }
}
```

**macOS 示例**

```json
{
  "mcpServers": {
    "mist": {
      "command": "/Applications/Mist.app/Contents/MacOS/mist-mcp",
      "args": ["--allow-write"]
    }
  }
}
```

Linux 的 command 改为解压后 mist-mcp 的绝对路径，如 /home/alex/Mist/mist-mcp。桌面程序用 mist-note，MCP 客户端用 mist-mcp。

| 工具 | 用途 | 参数 |
| --- | --- | --- |
| list_tags | 获取三个标签的编号和名称 | 无 |
| list_notes | 查询已保存记录，支持关键词、标签和待办状态筛选 | query、tag、done、offset、limit 均可选 |
| get_note | 读取单条记录 | id |
| list_completed | 查询一天的已完成任务，默认今天 | date 可填 YYYY-MM-DD 或 unknown，支持 offset、limit |
| rename_tag | 全局重命名已有标签，需要写权限 | tag 取 1 至 3，name 一至四字 |
| create_note | 新建待办或随记，需要写权限 | text 必填，tag、memo、star 可选 |
| update_note | 按稳定 ID 局部更新，需要写权限 | id 必填，text、tag、star、done 可选 |

tag 为 0 表示无标签。列表默认每页 30 条，最多 100 条。completed_at 为带时区的 RFC 3339 时间，remind_at 为 Unix 秒。应用空闲时约一秒刷新，编辑期间延迟同步。若两端同时改写同一条正文，桌面端会保留一份新副本。请避免同时重命名同一标签。

例如，向客户端提出「查询今天完成的所有工作任务，按时间整理日报，保留技术名词，不推测未记录的工作」。需要写入时可用「先列出标签，在工作下新增一条待办，内容为核对日报数据」。

只给信任的客户端配置此服务。只读模式也能读取所有已保存的非回收站正文，客户端可能将工具返回值交给其使用的模型。建议启用客户端的工具调用确认。接口不开放任意 SQL、文件访问、删除、回收站和未提交草稿。

## 用法

1. 选择工作、生活或灵感再输入内容，按回车或点箭头添加。选“全部”时新增的记录不带标签。铅笔按钮可以重命名三个标签，每个最多四个字。
2. 点输入框左侧图标切换待办与随记。点击列表文字进入编辑，可输入多行、换标签或置顶。点保存或按 Ctrl / Cmd + Enter。编辑页的 × 或 Esc 放弃本次编辑。
3. 勾选待办后，展开“已完成”可以找回。删除后点击顶部的“撤销”可还原最近一条删除，退出后失效。
4. 拖动顶部标题或日期区域移动窗口。图钉控制窗口置顶，旁边的小胶囊或 Esc 切换显示模式。胶囊按当前标签显示置顶优先的首条未完成待办和剩余数量。没有待办时优先展示随记。点击左侧圆圈完成任务，拖动文字移动，轻点文字展开，点加号直接进入输入框。
5. 主窗口右上角 × 退出。自动保存列表、快速输入草稿、标签筛选、窗口置顶和胶囊模式。编辑页的更改需要先保存。

## 搜索、回收站与提醒

- 点击放大镜，或在主窗口或胶囊按 Ctrl+F（Mac 用 Command+F）。搜索实时匹配所有标签、已完成项和多行正文，不受主列表标签筛选影响。空格分开的词要全部匹配，例如输入「工作 rust」可以找到工作标签里提到 Rust 的记录。回车打开首条结果，Esc 逐层返回。
- 搜索使用已加载数据的 Unicode 小写子串匹配，支持中文单字和标点。结果显示首个正文命中片段并高亮。未使用 FTS5，查询时间随记录总字数增长。待提醒按时间排序，回收站按删除时间倒序。
- 点编辑页「删除」会移入回收站，记录不会定期清空。点主窗口的垃圾桶图标可搜索、查看、恢复或二次确认永久删除。恢复时保留尚未到期的提醒并清除已过期提醒。永久删除只影响当前数据库中的记录，旧备份和旧 JSON 仍可能保留副本。
- 打开待办或随记，点「提醒」，选择快捷时间或输入本地时间，如 `2030-08-15 09:30`，再回到编辑页保存。自定义时间须在未来，夏令时跳变时不存在或有歧义的时间会被拒绝。点清单上的蓝色时间可直接进入设置，再保存。完成待办会取消提醒。
- 提醒为一次性应用内弹窗。到点时会请求窗口置顶并从胶囊展开。可推迟 10 分钟、知道了或完成待办。弹窗处理后恢复之前的胶囊和置顶状态。应用需保持运行，退出后没有后台服务或系统推送，错过的提醒会在下次启动时补发。系统休眠、窗口管理器限制可能影响显示时间。

## 本机数据

使用 rusqlite 访问本地 SQLite 数据库，无需安装数据库服务。Windows 和 Linux 内置 SQLite，macOS 使用系统 SQLite。数据未加密。

- Windows — `%LOCALAPPDATA%\MistNote\notes.sqlite3`
- macOS — `~/Library/Application Support/MistNote/notes.sqlite3`
- Linux — `$XDG_DATA_HOME/MistNote/notes.sqlite3`，默认 `~/.local/share/MistNote/notes.sqlite3`

### 升级与备份

1. 先退出旧版并备份 MistNote 目录。v0.3 和 v0.4 数据库在首次打开时通过事务升级为版本 3。升级后旧版无法直接读取，如需降级请恢复升级前备份。首次初始化数据库时，应用会自动导入同目录的 notes.json，读回核对成功后才提交事务。旧 JSON 会原样保留。若旧文件无法解析，请先检查内容并从备份恢复，再重新启动。
2. 后续启动只读写 SQLite。不要交替使用两个版本，旧版对 JSON 的修改不会同步到新版，退回旧版也看不到 SQLite 的新增记录。
3. 备份前正常退出应用，复制整个 MistNote 目录。恢复时先退出，另存现有目录，再整体恢复备份，避免混用不同版本的数据库及日志。请勿直接删除数据库来重新导入旧文件，这可能丢失升级后的修改。

### 存储结构

初始表定义在 src/schema.sql，src/migration_2.sql 增加删除时间 deleted_at 和提醒时间 remind_at（Unix 秒），src/migration_3.sql 增加稳定 ID 和完成时间，数据库版本由 PRAGMA user_version 管理。notes 存储待办和随记，slot 表示从旧到新的有序位置，删除记录时可能重新编号。tags 存储标签名称。settings 存储筛选、窗口置顶、胶囊模式及输入草稿。每次保存通过单个事务提交变化，继续使用 mist.lock 避免多个实例互相覆盖。

## 开发

src/main.rs 管理原生窗口和交互，src/features.rs 管理搜索、回收站和提醒，src/art.rs 绘制图标与控件，src/timeline.rs 绘制每日时间轴，src/mcp.rs 实现客户端工具协议，src/model.rs 负责排序、筛选与本地存储。使用 Cargo.lock 固定依赖。截图中仅为演示数据。

## 外观

默认跟随系统浅色或深色外观。桌面环境没有提供主题时默认浅色。可用命令行参数 `--dark` 或 `--light` 指定本次启动的主题。分段控件切换标签，右侧灰色文字显示分类。切换到单个分类后会自动隐藏重复的分类名称。
