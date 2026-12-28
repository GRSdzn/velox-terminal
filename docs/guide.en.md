# Velox Terminal user guide

[Overview](../README.md) · [Русский](guide.ru.md) · [Español](guide.es.md) · [Downloads](https://github.com/GRSdzn/velox-terminal/releases/latest)

## Get started

Choose the **installer** for a Start menu shortcut and optional **Open with Velox** integration in File Explorer. Choose the **portable ZIP** to run `velox.exe` directly from a writable folder. Both builds run on Windows x64 with ConPTY and OpenGL. Rust is only required for development.

The installer lets you choose English, Russian or Spanish and the installation directory. Change the UI language later under **Settings → General**. The language of your shell and its output is controlled by the shell itself.

Start Velox in a particular folder from PowerShell with this command.

```powershell
.\velox.exe --directory "D:\My projects"
```

## Keyboard shortcuts

| What you want to do | Default shortcut |
| --- | --- |
| Open a tab | `Ctrl+Shift+T` |
| Open a tab in the current group | `Ctrl+Alt+N` |
| Duplicate the tab or group in new shells | `Ctrl+Alt+D` |
| Move a tab left or right | `Ctrl+Shift+PageUp` / `Ctrl+Shift+PageDown` |
| Switch tabs | `Ctrl+Tab` / `Ctrl+Shift+Tab` |
| Find a tab by name, number or folder | `Ctrl+Shift+A` |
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

## Arrange tabs and panes

Click the [tab count](tabs-en.png) or press **Ctrl+Shift+A** to search open tabs by name, number or folder. Use the arrow keys to select a result and press **Enter** to switch. Scroll over the tab bar to cycle through tabs. Arrows next to the count appear when space allows and some tabs are hidden. With three or more shell tabs, Velox uses folder names to distinguish identical shell profiles in different directories. Your custom tab names always take priority.

Open **…** for actions such as search, split and focus mode. Wider windows also show shortcuts in the status bar. Click the terminal dimensions there to pick a layout.

In **Settings → General**, choose **Accordion** to expand the active group in the tab bar. Click the group count to keep it open when you switch away. Choose **Vertical** for a sidebar on either side. Drag its inner edge to resize it or double-click the edge to reset its width.

![Expanded Atlas group](accordion-en.png)

- Ctrl-click individual tabs or Shift-click a range, then drag the selection together or right-click to group, tile, pin or close it. Esc clears the selection. **Ctrl+Shift+G** lets you name and color a group. Drag a member to reorder it.
- **Ctrl+Tab** and **Ctrl+Shift+A** reach individual sessions inside groups. **Shift + wheel** scrolls the horizontal strip without changing the active shell. General settings include cycling by recent use, opening next to the active tab, returning to the previous tab on close, a stacking delay and optional terminal previews. Leave previews off when sharing sensitive output.
- Ctrl-drag a tab or group to the insertion line to place a copy there. **Ctrl+Alt+D** puts the copy next to the original.
- Right-click to close tabs on either side or all other tabs. Bulk close skips pins and asks for confirmation. **Recently closed** keeps up to ten entries per window. Duplicate and restore launch fresh shells with the saved profiles and folders. Running processes and terminal history stay with the original shells.

Drag a tab to the left, right, top or bottom edge of the terminal. The highlighted area shows where the pane will land. To split off a pane, drag its header into empty space in the tab bar. Drop one tab on another to create a stack.

![Detach a pane and drag its tab back to the right edge](split-panes.gif)

Right-click a tab for pinning and layout actions. A pin keeps the tab at the front and protects it against accidental closure. In compact mode, click the group count to pick a pane. With tabs on the left, use the chevron to collapse a group. **Esc** returns from focus mode.

The drop-down shortcut works inside Velox by default. In **Settings → Window**, enable the global shortcut to bring the running terminal above other apps. Press it again while Velox is active to restore the previous window placement.

Double-click a pane header to zoom it or a divider to balance a split. Drop files or folders in a pane to insert quoted paths. **Ctrl+click** opens an HTTP or HTTPS link and **Ctrl+right-click** copies it. In mouse-aware console applications, hold **Shift** to select text. In search, use **Enter** for older matches and **Shift+Enter** for newer ones.

## Follow a command

The time in the status bar doubles as a button to copy the last result. Velox recognizes ordinary PowerShell and CMD prompts and common Bash prompts ending in `$ `. It shows an exit code only if a shell reports one via OSC 133 or 633. Custom prompts, wrapped input, resizing the terminal and lines evicted from scrollback can make output unavailable. The optional alert for tasks lasting at least ten seconds takes you back to the pane that finished.

## Check for updates

Open [Settings → Updates](updates.png) and select **Check for updates**. Velox contacts GitHub only when you press the button. A small dot marks the section if a newer stable release is available. You can compare release notes before choosing the installer or portable ZIP. Your browser handles the download.

Save your work and close Velox before installing over the existing installation. For a portable copy, replace `velox.exe` in the extracted folder and keep your local settings, language and workspace files.

## Return to a project

Open the folder button or press **Ctrl+Shift+S**. Name the layout and save it. A workspace remembers up to 32 shell profiles and local folders, group names, pane titles, split ratios and focus. Reopening it adds tabs to the current window. Velox starts fresh shells and never replays commands. **Restore session on launch** is optional. Opening a folder from Explorer always starts in that folder and leaves the saved session alone.

Workspaces live in `velox.workspaces.json` beside the executable. Session restore uses `velox.session.json` in the same folder. Both files can contain private paths. Standard PowerShell and CMD prompts let Velox follow directory changes. With other shells or custom prompts, expect the last recognized Windows directory, usually the launch folder.

## Work in context

Suggestions are off by default. Press **Ctrl+Alt+H** to turn them on. Type `git st` and press **Right** to complete `git status`. Press **Enter** to run it. When enabled, Velox reads the visible prompt and checks local project markers, paths and Git refs in the background. The completion engine keeps no command history and makes no network requests.

In v0.4.0, use **Ctrl+Right** for one word or **Esc** to dismiss. Try `cargo test --rel` or `git status --sh`. A suggestion that would run past the right edge appears next to the cursor. Press **Ctrl+Space** to [browse completions](completions.png). Filter by command or description, use the arrows to select a match and press **Tab** or **Enter** to insert it. Outside the menu, **Tab** still goes to your shell.

With standard PowerShell and CMD prompts, try `git switch fe` for local branches, `git add README.md sr` for another path or `npm run ` for script names from a local `package.json`. The latter also works with pnpm, Yarn and Bun. Velox reads script names without running them. For paths with spaces, start the argument with a double quote. PowerShell also supports single quotes and escaped spaces.

Git Bash and WSL support the built-in command dictionary. Custom prompts and commands that wrap off the screen may prevent suggestions.

| [Four-pane grid](grid.png) | [General settings and language](appearance.png) |
| --- | --- |
| ![Four panes](grid.png) | ![General settings](appearance.png) |

## Make it yours

Press **Ctrl+,** to open Settings at the end of the tab bar. Drag it to a new position, including in the sidebar. **Ctrl+1…9** follows the order in **Ctrl+Shift+A**. Closing Settings resets its position. Switch to a shell with **Ctrl+Tab** and come back without losing your settings search. Use **General** to export or import a JSON file with preferences, colors and shortcuts. The UI language, custom font path, global shortcut activation and session restoration stay local. Importing requires confirmation.

On first launch, builds from source use [Mono](mono.png). Paths and commands use shades of gray, with muted ANSI colors for diagnostics. To switch an existing profile, choose **Terminal area → Mono** and click **Use Mono for interface too**. Edits to other palettes are preserved.

In **Settings → Colors**, choose **Terminal area** for the shell or **Velox interface** for tabs, menus and controls. Click a command, the cursor or the background in the sample to select that color. The editor names the element and explains where the color appears. Pick a swatch, paste a hex value such as `#201A31` or change the RGB values. **Reset** affects only the selected color.

![Interactive command line sample and terminal color editor](colors-en.png)

Under **Terminal area**, **Links and highlights** controls links, search matches and the current line. **Interface accent** applies to buttons, switches and the active tab indicator. Changing a terminal palette preserves the interface theme and its colors. The [quick appearance menu](quick.png) leaves the terminal visible. In **Colors**, edit the colors of commands, options, arguments and operators independently. The renderer preserves explicit shell colors. In **Terminal**, toggle the current line highlight, command separators and syntax highlighting. In **Font and cursor**, adjust cursor opacity and blinking. Disabling smooth transitions also stops the blink.

Import [Aurora](../themes/aurora.json) in **Settings → Colors → Terminal area**, choose a monospaced TTF or OTF font, or remap shortcuts. Adjust background transparency with **Ctrl+Shift+Wheel**. Blur depends on Windows composition settings. Preferences are stored in `velox.ini` and `velox.lang` beside the executable.
