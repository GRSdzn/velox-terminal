<div align="center">
  <img src="assets/velox.png" width="104" alt="Velox logo">

# Velox Terminal

**A Windows terminal for working across multiple shells, written in Rust.**

[![Windows build](https://github.com/GRSdzn/velox-terminal/actions/workflows/windows.yml/badge.svg)](https://github.com/GRSdzn/velox-terminal/actions/workflows/windows.yml)
[![Windows x64](https://img.shields.io/badge/Windows-x64-74d6ff?style=flat-square)](https://github.com/GRSdzn/velox-terminal/releases/latest)
[![MIT](https://img.shields.io/badge/License-MIT-46edb4?style=flat-square)](LICENSE)

[Download for Windows](https://github.com/GRSdzn/velox-terminal/releases/latest) &nbsp; · &nbsp; [Русский](docs/guide.ru.md) &nbsp; · &nbsp; [Español](docs/guide.es.md) &nbsp; · &nbsp; [Release notes](CHANGELOG.md)

</div>

![Velox with two live PowerShell panes, a Git branch indicator and a Cargo completion](docs/workspace.png)

Drag a running tab to the edge of the window to put two shells side by side. Drop it on another tab to group them. Switch between a stack, rows, columns and a grid while your commands keep running.

## Get started

Choose the **installer** for a Start menu shortcut and optional **Open with Velox** integration in File Explorer. Choose the **portable ZIP** to run `velox.exe` directly from a writable folder. Both builds run on Windows x64 with ConPTY and OpenGL. Rust is only required for development.

The installer lets you choose English, Russian or Spanish and the installation directory. Change the UI language later under **Settings → Appearance**. The language of your shell and its output is controlled by the shell itself.

| What you want to do | Default shortcut |
| --- | --- |
| Find any action | `Ctrl+Shift+K` |
| Open PowerShell, CMD, Git Bash or WSL when installed | `Ctrl+Shift+P` |
| Add a pane on the right or below | `Ctrl+Shift+D` / `Alt+Shift+D` |
| Change the group layout | `Ctrl+Shift+G` |
| Move between panes | `Alt+Arrow` |
| Detach or close a pane | `Ctrl+Shift+U` / `Ctrl+Shift+W` |
| Toggle local suggestions | `Ctrl+Alt+H` |
| Open settings | `Ctrl+,` |

## Work in context

Type `git st` and press **Right** to complete `git status`. Press **Enter** to run it. Suggestions are off by default. When enabled, Velox reads the visible prompt and checks local project markers, paths and Git refs in the background. The completion engine keeps no command history and makes no network requests.

Standard PowerShell and CMD prompts support project and branch detection. Git Bash and WSL support the built-in command dictionary. Custom prompts and wrapped commands may prevent suggestions. Session groups last until you close the window.

| [Two-level tabs and grid](docs/grid.png) | [Custom fonts and languages](docs/appearance.png) |
| --- | --- |
| ![Four panes](docs/grid.png) | ![Appearance settings](docs/appearance.png) |

## Make it yours

Import [Aurora](themes/aurora.json) in **Settings → Colors**, choose a monospaced TTF or OTF font, or remap shortcuts. Adjust background transparency with **Ctrl+Shift+Wheel**. Blur depends on Windows composition settings. Preferences are stored in `velox.ini` and `velox.lang` beside the executable.

```powershell
.\velox.exe --directory "D:\My projects"
```

## Build and contribute

Use stable Rust on Windows x64 with the MSVC C++ build tools and Windows SDK. The UI uses egui and OpenGL. Shells run through ConPTY via portable-pty, and vt100 parses the output.

```powershell
cargo build --release --locked
.\target\release\velox.exe
cargo fmt --check
cargo clippy --release --locked --all-targets -- -D warnings
cargo test --release --locked
```

Tests start temporary CMD and Windows PowerShell sessions. For the installer and portable package, run [scripts/package.ps1](scripts/package.ps1) after building, with NSIS 3 on PATH. The optional [GNU setup](docs/guide.ru.md) keeps the toolchain on drive D.

When reporting a problem, include your Windows version, shell, a minimal reproduction and the expected result. Remove personal data from logs and screenshots.

[MIT license](LICENSE)
