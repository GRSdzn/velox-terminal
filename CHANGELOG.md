# Velox Terminal v0.5.1

## Navigate terminal output

- Hold Ctrl over a link to see its destination directly above the text. Ctrl+click opens a website in your browser or a local text file in the editor. Ctrl+right-click copies the address and shows a checkmark when copying succeeds.
- Press Ctrl+Shift+O to label visible links, paths and commit hashes. Type the letters to open a target, hold Ctrl to copy it or Shift to insert it without running a command.
- At standard CMD, Windows PowerShell and Codex prompts, Ctrl+Shift+Left or Right selects words within one input row. Copy, delete or type to replace the selection.

## Smoother Codex chat

- In supported Codex CLI views, the wheel scrolls three lines per notch while the input stays in place. Hold Shift to scroll the terminal buffer.
- Command highlighting uses your ANSI palette to distinguish requests, tool activity and elapsed time. Explicit colors from the CLI take priority.

## Build diagnostics and local checkpoints

- Ctrl+Alt+B opens problems from the last recognized build. Use F8 and Shift+F8 to jump between source locations.
- Ctrl+Alt+L lets you save a local checkpoint, compare files and restore a version in the editor. Review it before pressing Ctrl+S to write to disk.
- Checkpoints are compressed without encryption and do not follow Git ignore rules. Avoid folders with private data.

## Update from 0.5.0

Save your work, then choose Settings → Updates → Update and restart. Tabs and folders reopen in fresh shells. Running commands stop. For earlier versions, use the Windows x64 installer or portable ZIP below.

---

# Velox Terminal v0.5.0

## Screenshots and chat history

- Paste up to eight pictures into a shell with Ctrl+V. Preview each screenshot, click to copy its path, or press Tab to insert the paths without running a command. Esc removes unused copies.
- In compatible versions of Codex CLI on Windows, paste an image as a numbered attachment in PowerShell or CMD. Hover over a recognized marker to see its preview and click to copy the PNG path.
- Scroll through Codex chat history with the mouse wheel when the app redraws its own transcript. Hold Shift to scroll Velox's local buffer.

## Windows and tabs

- Snap Velox beside another window to use square corners. Detach it to restore your rounded corner preference on Windows 10 version 1903 and later.
- Open another window with Ctrl+Shift+N. Drag live tabs, groups or selected tabs between windows. Right-click a tab to move it to a new window.
- Change transparency and blur while working. The preview and open terminal windows update without restarting Velox.

## Files and optional Git integration

- The file browser and editor are included with the terminal. Enable Git in Setup or in Settings → General. Choose Velox Max in Setup to select all optional components.
- Press Ctrl+Alt+E for the keyboard-driven file tree and Ctrl+P to find files. F11 expands the panel with a side-by-side tree and editor on wide screens.
- Edit multiple files with syntax highlighting, word selection and deletion, block indentation, text search and line navigation. Ctrl+S saves and Ctrl+W closes the active file.
- Paste into a Markdown document to save a PNG beside the file and insert a relative image link.
- Press Ctrl+Alt+G for a color-coded commit graph, branch switching and creation, working tree changes and staged diffs. Requires Git for Windows on PATH.

## Update and restart

- Upgrading from 0.4.0 or earlier? Save your work and use the installer or portable ZIP for this release. The new updater is included in 0.5.0.
- For future releases, choose Settings → Updates → Update and restart. Velox downloads the Windows package, checks its SHA-256 digest and replaces only the app executable.
- Watch the download progress or cancel it. The original window stays open until the new version has reopened your tabs and local folders.
- Save your work before updating. Shells start fresh and running commands stop. A manual installer and portable ZIP remain available.

---

# Velox Terminal v0.4.0

## Tabs and groups

- Press Ctrl+Shift+A to find a tab by name, number or directory. Drag the Settings tab to keep it where you want it.
- Ctrl-click tabs to select them, then right-click to group them or arrange them in a grid. Choose two rows, compact indicators, an accordion or a sidebar on either side.

## Local completions

- Enable suggestions with Ctrl+Alt+H. Try `git status --sh` or `cargo test --rel`. Right accepts the whole suggestion, Ctrl+Right accepts one word and Esc dismisses it.
- Press Ctrl+Space to search commands, descriptions, branches and paths. Tab and Enter insert the selection without running it. The filter also recognizes English keys typed with a Russian keyboard layout.
- PowerShell and CMD can complete later path arguments and local package.json script names. Velox reads script names without running the scripts.

## Mono and settings

- New installations start with the Mono interface and terminal palette. Existing color choices stay in place. Apply Mono to either area or both in Settings → Colors.
- Theme transitions start from the last visible frame. The color preview uses the same selection contrast as the terminal.
- Settings exports from 0.3.3 can be imported with their custom colors and shortcuts.

---

# Velox Terminal v0.3.3

## Independent colors for Velox and the terminal

- Open **Settings → Colors** to set the terminal and Velox backgrounds side by side. Pick a color, enter a hex value or adjust the RGB sliders. Reset just the selected color.
- Choose a separate accent for each. The terminal palette controls links and line highlights. The Velox theme controls tabs, menus and settings, with text and icons that adapt to light or dark backgrounds.
- Changing the interface theme keeps your terminal palette. Switching, importing or resetting a terminal palette leaves the interface alone. Exported preferences include both sets of colors.

## Also included since v0.3.1

- Interactive console apps start with the correct pane dimensions. This fixes a missing first character near the bottom of the window.
- Settings keep their layout during fast navigation. Clicking a control no longer drags the page along with the mouse.
- In maximized and full-screen windows you can click or drag tabs at the very top of the screen. A click above the close button selects the tab.

---

# Velox Terminal v0.3.2

## Input, settings and tabs

- Fixed a missing first character in interactive console apps. New tabs, splits and restored workspaces now start with the correct number of rows and columns.
- Settings sections open at their final width on the first frame. Switching an option keeps every label visible.
- In maximized and full-screen windows, click or drag a tab from the top edge of the screen. Clicking above the close button selects the tab.

---

# Velox Terminal v0.3.1

## Manual updates

- Open Settings → Updates to check the latest stable GitHub release. Velox makes no update requests when it starts.
- Read the release notes and compare the published version with the running version.
- Choose the Windows x64 installer or portable ZIP. Your browser handles the download. Save your work and close Velox before replacing the application.
- When updating, the installer preselects your language and File Explorer integration preference. You can change both during setup.
- If the GitHub API is rate-limited, Velox checks the public release page and reads the changelog for the published tag.

---

# Velox Terminal v0.3.0

Settings now open in their own tab. Keep a section and its search open as you switch between shells, or press **Ctrl+Shift+,** to tune the live terminal.

## Highlights

- **Workspace**. Pin tabs, collapse groups in the sidebar and switch panes from the group count in compact mode. Split panes share a single set of headers. Right-click a title for actions.
- **Focus and drop-down modes**. Press **Ctrl+Shift+F11** for a single pane or **Ctrl+Alt+Space** to dock Velox above other windows. A global shortcut is optional.
- **Command feedback**. Click the duration to copy the last output. Shells with OSC 133 or 633 integration can report exit codes. Optional alerts link back to the pane that finished.
- **Appearance**. Preview the actual font and palette, customize four command colors, adjust cursor opacity and blinking, and toggle line highlights and separators.
- **Portable preferences**. Import and export a JSON file with colors, shortcuts and other settings. Local font paths and session data are excluded.

## Compatibility

Existing INI files and saved workspaces are supported. Output detection depends on the prompt or shell markers and the retained scrollback. A resize can invalidate a result. The installer and portable executable are unsigned.

---

# Velox Terminal v0.2.0

Save a project layout, pick up where you left off and move between shells without losing your place.

## Highlights

- **Workspaces** save tabs, group layouts, profiles, pane names, local folders, split ratios and focus. Open them with **Ctrl+Shift+S**. Enable session restore to reuse the last layout at startup. Explorer launches still open your chosen folder.
- **Pane controls** include zoom, a double-click divider reset and **Ctrl+Shift+R** to reopen a closed tab or pane. Closing a window with multiple live sessions asks for confirmation by default.
- **Search** supports case sensitivity, regular expressions, highlighted matches, counts and navigation in both directions. Use **Ctrl+Shift+F**, then **Enter** or **Shift+Enter**.
- **Local completions** offer a filterable list with **Ctrl+Space** after you enable suggestions. The command palette also searches open tabs and accepts partial matches.
- **Mouse controls** include file drops, Ctrl+click web links, word and line selection, a draggable history scrollbar, Ctrl+wheel font zoom and mouse reports for compatible console applications.
- **Settings** now have six searchable sections, a live preview and a compact layout for smaller windows. All new controls are available in English, Russian and Spanish.
- **Rendering** reuses styled text runs when the grid is unchanged. Hidden tabs signal new activity once while their output continues to be parsed. The terminal parser is now vt100 0.18.1.

## Upgrade notes

Existing preferences and custom key bindings are retained. The installer and portable build are unsigned. Saved workspaces contain profile names and paths in plain text beside the executable. Keep those files private. Restoring a layout starts fresh processes without replaying commands or recovering scrollback. Standard PowerShell and CMD prompts provide the most reliable folder tracking.

---

# Velox Terminal v0.1.0

The first Windows x64 release of Velox brings live shell sessions, tab groups and local completions into one Rust application.

## Choose a download

- **Windows x64 Setup** lets you choose English, Russian or Spanish, select an installation folder and optionally add **Open with Velox** to File Explorer. The context menu works on folders, drives and empty space inside a folder.
- **Portable ZIP** includes `velox.exe`, the Aurora palette, documentation and the MIT license. Extract it to a writable folder and run the executable.
- **SHA256SUMS.txt** contains checksums for both downloads. Run `Get-FileHash .\velox-terminal-0.1.0-windows-x64-setup.exe` to check the installer.

## Try it in a minute

1. Open a second tab with **Ctrl+Shift+T** and drag it to the edge of the window.
2. Use **Ctrl+Shift+G** to switch between a stack, columns, rows and a grid.
3. In PowerShell or CMD, press **Ctrl+Alt+H** to enable local suggestions. Type `git st`, then press **Right** to complete the command. Press **Enter** to run it.
4. Open **Ctrl+Shift+K** to find actions. In **Settings**, choose a font, import `aurora.json`, remap shortcuts or adjust background transparency.

## Before you install

These builds are unsigned. Windows may show a publisher warning. The installer runs for the current user. The portable build does not register Explorer actions.

Project and Git detection work with standard PowerShell and CMD prompts. Git Bash and WSL use the built-in suggestion dictionary. Blur depends on Windows settings. Tab groups are not restored after closing the application.
