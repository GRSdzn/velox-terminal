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
| Save or reopen a workspace | `Ctrl+Shift+S` |
| Reopen a closed pane or tab in a fresh shell | `Ctrl+Shift+R` |
| Zoom the active pane or restore the split | `Ctrl+Shift+Enter` |
| Jump to one of the first nine tabs | `Ctrl+1` through `Ctrl+9` |
| Search output, with optional case sensitivity and regex | `Ctrl+Shift+F` |
| Open PowerShell, CMD, Git Bash or WSL when installed | `Ctrl+Shift+P` |
| Add a pane on the right or below | `Ctrl+Shift+D` / `Alt+Shift+D` |
| Change the group layout | `Ctrl+Shift+G` |
| Move between panes | `Alt+Arrow` |
| Detach or close a pane | `Ctrl+Shift+U` / `Ctrl+Shift+W` |
| Toggle local suggestions | `Ctrl+Alt+H` |
| List and filter completions when suggestions are enabled | `Ctrl+Space` |
| Open the settings tab | `Ctrl+,` |
| Change theme, font size and transparency over the live terminal | `Ctrl+Shift+,` |
| Pin or unpin the current tab | `Ctrl+Alt+P` |
| Focus on one pane and hide the window controls | `Ctrl+Shift+F11` |
| Toggle the drop-down terminal | `Ctrl+Alt+Space` |
| Copy the last command's output | `Ctrl+Alt+C` |

Right-click a tab for pinning and layout actions. A pin keeps the tab at the front and protects it against accidental closure. In compact mode, click the group count to pick a pane. With tabs on the left, use the chevron to collapse a group. **Esc** returns from focus mode.

The drop-down shortcut works inside Velox by default. In **Settings → Window**, enable the global shortcut to bring the running terminal above other apps. Press it again while Velox is active to restore the previous window placement.

## Follow a command

The time in the status bar doubles as a button to copy the last result. Velox recognizes ordinary PowerShell and CMD prompts and common Bash prompts ending in `$ `. It shows an exit code only if a shell reports one via OSC 133 or 633. Custom prompts, wrapped input, resizing the terminal and lines evicted from scrollback can make output unavailable. The optional alert for tasks lasting at least ten seconds takes you back to the pane that finished.

## Check for updates

Open [Settings → Updates](docs/updates.png) and select **Check for updates**. Velox contacts GitHub only when you press the button. A small dot marks the section if a newer stable release is available. You can compare release notes before choosing the installer or portable ZIP. Your browser handles the download.

Save your work and close Velox before installing over the existing installation. For a portable copy, replace `velox.exe` in the extracted folder and keep your local settings, language and workspace files.

## Return to a project

Open the folder button or press **Ctrl+Shift+S**. Name the layout and save it. A workspace remembers up to 32 shell profiles and local folders, group names, pane titles, split ratios and focus. Reopening it adds tabs to the current window. Velox starts fresh shells and never replays commands. **Restore session on launch** is optional. Opening a folder from Explorer always starts in that folder and leaves the saved session alone.

Workspaces live in `velox.workspaces.json` beside the executable. Session restore uses `velox.session.json` in the same folder. Both files can contain private paths. Standard PowerShell and CMD prompts let Velox follow directory changes. With other shells or custom prompts, expect the last recognized Windows directory, usually the launch folder.

Double-click a pane header to zoom it or a divider to balance a split. Drop files or folders in a pane to insert quoted paths. **Ctrl+click** opens an HTTP or HTTPS link and **Ctrl+right-click** copies it. In mouse-aware console applications, hold **Shift** to select text. In search, use **Enter** for older matches and **Shift+Enter** for newer ones.

## Work in context

Type `git st` and press **Right** to complete `git status`. Press **Enter** to run it. Suggestions are off by default. When enabled, Velox reads the visible prompt and checks local project markers, paths and Git refs in the background. The completion engine keeps no command history and makes no network requests.

Standard PowerShell and CMD prompts support project and branch detection. Git Bash and WSL support the built-in command dictionary. Custom prompts and wrapped commands may prevent suggestions. Press **Ctrl+Space** to [browse completions](docs/completions.png). Filter the list, move with the arrow keys and press **Enter** to insert the selected text.

| [Four-pane grid](docs/grid.png) | [Appearance and language](docs/appearance.png) |
| --- | --- |
| ![Four panes](docs/grid.png) | ![Appearance settings](docs/appearance.png) |

## Make it yours

Press **Ctrl+,** to open a settings tab. Switch to a shell with **Ctrl+Tab** and come back without losing your settings search. Use **Appearance** to export or import a JSON file with preferences, colors and shortcuts. The UI language, custom font path, global shortcut activation and session restoration stay local. Importing requires confirmation.

The [quick appearance menu](docs/quick.png) leaves the terminal visible. In **Colors**, edit the colors of commands, options, arguments and operators independently. The renderer preserves explicit shell colors. In **Terminal**, toggle the current line highlight, command separators and syntax highlighting. In **Font and cursor**, adjust cursor opacity and blinking. Disabling smooth transitions also stops the blink.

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

Tests start temporary CMD and Windows PowerShell sessions. For the installer and portable package, run [scripts/package.ps1](scripts/package.ps1) after building, with NSIS 3 on PATH. Packages and SHA-256 checksums go into a versioned folder under `dist`. The optional [GNU setup](docs/guide.ru.md) keeps the toolchain on drive D.

For each new version, add a `# Velox Terminal vX.Y.Z` section at the top of `CHANGELOG.md` before building. Packaging extracts that entry to `dist/vX.Y.Z/RELEASE_NOTES.md` for the GitHub release description. Publish the generated files with their original names under the matching stable tag. The update page reads the release description, with the tagged changelog as a fallback.

When reporting a problem, include your Windows version, shell, a minimal reproduction and the expected result. Remove personal data from logs and screenshots.

[MIT license](LICENSE)
