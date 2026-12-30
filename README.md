<div align="center">
  <img src="assets/icon.png" width="64" height="64" alt="">

# Velox Terminal

**A Windows terminal written in Rust with tab groups, split panes and local command completion.**

PowerShell · CMD · Git Bash · WSL

[![Windows build](https://github.com/GRSdzn/velox-terminal/actions/workflows/windows.yml/badge.svg?branch=main)](https://github.com/GRSdzn/velox-terminal/actions/workflows/windows.yml)
[![Latest release](https://img.shields.io/github/v/release/GRSdzn/velox-terminal?label=release&color=5fdcbb)](https://github.com/GRSdzn/velox-terminal/releases/latest)
[![MIT license](https://img.shields.io/badge/license-MIT-91acff)](LICENSE)

**[Windows x64 installer · v0.5.1](https://github.com/GRSdzn/velox-terminal/releases/download/v0.5.1/velox-terminal-0.5.1-windows-x64-setup.exe)** &nbsp; · &nbsp; **[Portable ZIP](https://github.com/GRSdzn/velox-terminal/releases/download/v0.5.1/velox-terminal-0.5.1-windows-x64-portable.zip)** &nbsp; · &nbsp; [SHA-256](https://github.com/GRSdzn/velox-terminal/releases/download/v0.5.1/SHA256SUMS.txt)

[English guide](docs/guide.en.md) &nbsp; · &nbsp; [Русский](docs/guide.ru.md) &nbsp; · &nbsp; [Español](docs/guide.es.md) &nbsp; · &nbsp; [What's new](CHANGELOG.md)

</div>

Drag a tab to the edge of the window to put a test run beside your editor. Drop it on another tab to group the sessions. Pull a pane back into the tab bar when you want the space back.

![A PowerShell pane running tests moves out of a split into its own tab and back alongside Git output](docs/split-panes.gif)

## Try it in a minute

Install Velox or extract the ZIP to a writable folder and run `velox.exe`. Both versions need Windows x64 with ConPTY and OpenGL. The installer lets you choose the language, destination folder and **Open with Velox** shortcut in File Explorer.

1. Press **Ctrl+Shift+P** to open a second shell. Drag its tab to the right edge.
2. Double-click a pane header to zoom in. Double-click again to bring back the split.
3. Press **Ctrl+Shift+S** and save the workspace. Reopen it later with the same folders, shells, layout and focus. Each shell starts fresh. Velox never replays your commands.

## Files and optional Git integration

The file browser and editor are included with Velox Terminal. Check **Git graph and branches** in Setup to add the Git panel. **Velox Max** selects all optional components. You can toggle Git anytime in **Settings → General → Optional features**, including in the portable build.

| Open beside your shell | What you can do |
| --- | --- |
| **Ctrl+Alt+E** · Files | Navigate a project tree, find files with **Ctrl+P**, and switch between syntax-highlighted files with **Ctrl+Tab**. **F11** expands the editor. |
| **Ctrl+Alt+G** · Git | Follow branches and merges, inspect patches, switch or create local branches and compare staged and unstaged changes. Requires Git for Windows on PATH. |

See the [file browser](docs/files.png), [commit graph](docs/git-graph.png) and [guide](docs/guide.en.md#files-and-git) for refresh, file limits and shortcuts.

![A Rust file with syntax highlighting beside the project tree in Velox](docs/files.png)

## Paste a screenshot

Press **Ctrl+V** with an image on the clipboard. Hover over the thumbnail for a larger preview and click it to copy the path. Use **Tab** to insert the queued paths or **Esc** to discard unused images. In Markdown, Velox creates a relative image link.

In compatible Windows versions of Codex CLI under PowerShell and CMD, images appear as numbered attachments. Hover over `[Image #1]` to inspect a picture pasted through Velox. Scroll through supported chat views three lines at a time. Hold **Shift** to scroll the terminal buffer.

## Local completion

Press **Ctrl+Alt+H** to turn on suggestions. Type `cargo test --` and press **Ctrl+Space** to browse the available flags. Filter by command or description, then press **Tab** or **Enter** to insert the selection. You decide when to run it.

![Velox suggests Cargo test flags with short descriptions in the Mono theme](docs/completions.png)

| While typing | What happens |
| --- | --- |
| `git st` then **→** | Completes `git status`. Use **Ctrl+→** for one word or **Esc** to dismiss. |
| `git switch fe` | Suggests matching local branches in the current repository. |
| `npm run ` | Reads script names from the project’s `package.json`. Also works with pnpm, Yarn and Bun. |
| `git add README.md sr` | Suggests a local path for the next argument. |

PowerShell and CMD support local project, branch and path suggestions with standard prompts. Git Bash and WSL use the built-in command dictionary. Suggestions are optional, work offline and keep no command history.

## Set up your workspace

| Feature | How to use it |
| --- | --- |
| [**Find a tab**](docs/tabs-en.png) | Press **Ctrl+Shift+A** and type a name, number or folder. Drag the Settings tab to keep it near the shells you use most. |
| [**Tab groups**](docs/accordion-en.png) | Ctrl-click tabs to select them, then right-click to stack or [tile them](docs/grid.png). Choose a second row, compact indicators, an accordion or a [vertical sidebar](docs/sidebar.png). |
| [**Independent colors**](docs/colors-en.png) | [Mono](docs/mono.png) is the default. Existing profiles keep their colors. In **Settings → Colors**, choose **Terminal area** or **Velox interface**. Click an element in the live sample to edit its color, or import [Aurora](themes/aurora.json) for the terminal. |
| [**Command output**](docs/workspace.png) | With suggestions enabled, follow the Git branch in the status bar. Copy the last command's output with **Ctrl+Alt+C** or search scrollback with **Ctrl+Shift+F**. |

Press **Ctrl+Shift+K** to find an action or **Ctrl+,** to change shortcuts, fonts, transparency and language. The [English guide](docs/guide.en.md) covers shell support, keyboard shortcuts, the drop-down terminal and workspace storage.

## Updates

Open [Settings → Updates](docs/updates.png) and choose **Check for updates**. Velox contacts GitHub only on request.

Starting with 0.5.0, save your work and choose **Update and restart** when a newer verified package is available. Velox reopens tabs and folders in fresh shells. Running commands stop. For 0.4.0 and earlier, use the [manual update instructions](docs/guide.en.md#check-for-updates).

## Build from source

Use stable Rust on Windows x64 with the MSVC C++ build tools and Windows SDK. Velox uses egui, OpenGL, portable-pty and vt100. Run the following in a fresh PowerShell window.

```powershell
git clone https://github.com/GRSdzn/velox-terminal.git
cd velox-terminal
cargo build --release --locked
.\target\release\velox.exe
```

[Report a bug or suggest a feature](https://github.com/GRSdzn/velox-terminal/issues/new/choose) in English, Russian or Spanish. The [contributing guide](CONTRIBUTING.md) covers the code layout, checks and packaging.

[MIT license](LICENSE)
