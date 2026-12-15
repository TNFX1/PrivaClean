# PrivaClean on Linux

Primary targets: **Arch Linux / CachyOS** (KDE Plasma, Wayland). Also built for Debian/Ubuntu (.deb),
Fedora/openSUSE (.rpm) and any distro via AppImage. All files are on the
[Releases](https://github.com/TNFX1/PrivaClean/releases) page.

## Install

Open a terminal **in the folder you downloaded the file to** (its name depends on your language:
*Downloads*, *İndirilenler*, …; in Dolphin: right-click → *Open Terminal Here*; in GNOME Files:
right-click → *Open in Terminal*), then run the line for your system.

### Arch Linux / CachyOS / Manjaro (recommended: native package)

Download `privaclean-<version>-1-x86_64.pkg.tar.zst` and run:
```bash
sudo pacman -U ./privaclean-*-x86_64.pkg.tar.zst
```
pacman installs the needed libraries (`webkit2gtk-4.1`, `gtk3`, …) from the official repos.

Optional extras:
```bash
sudo pacman -S --needed xdg-desktop-portal-kde   # KDE-style file dialogs (usually already on Plasma)
sudo pacman -S --needed python-nautilus          # right-click menu in GNOME Files
```

To build the package yourself instead (needs `cargo`, takes a few minutes):
```bash
git clone https://github.com/TNFX1/PrivaClean.git
cd PrivaClean/packaging/arch && PRIVACLEAN_LOCAL_SRC=../.. makepkg -si
```

### Debian / Ubuntu (22.04+) / Linux Mint
```bash
sudo apt install ./PrivaClean_*_amd64.deb        # package name: priva-clean
```
For the GNOME Files right-click menu: `sudo apt install python3-nautilus`.

### Fedora / openSUSE
```bash
sudo dnf install ./PrivaClean-*.x86_64.rpm       # openSUSE: sudo zypper install ./PrivaClean-*.x86_64.rpm
```
For the GNOME Files right-click menu: `sudo dnf install nautilus-python`.

### AppImage (any distro)
```bash
chmod +x PrivaClean_*_amd64.AppImage && ./PrivaClean_*_amd64.AppImage
```
The AppImage adds no menu entry and no right-click items by itself. Tools such as Gear Lever or
AppImageLauncher can add it to your menu.

### Check that it works
```bash
privaclean --help                 # packages only: prints the command-line usage
```
Then open **PrivaClean** from your app menu, or right-click a photo or document in Dolphin or GNOME
Files and choose **Remove hidden info**.

### Updating

Download the newer file and install it the same way; your settings are kept.

## Where things are

| What | Path |
| --- | --- |
| Cleaned files | next to the original as `name.clean.ext` (default), in a folder you pick, or over the original, as chosen in the window |
| Settings | `$XDG_CONFIG_HOME/privaclean/settings.json` (default `~/.config/privaclean/`), mode 0600 |
| Web engine data | `~/.local/share/com.privaclean.app/`: a few KB created by WebKitGTK itself. Holds no file contents or names. |
| Logs, history, recent files | none are written; the window's session list lives in memory and is gone when you quit |
| Binary (packages) | `/usr/bin/privaclean` |
| Desktop entry | `/usr/share/applications/com.privaclean.app.desktop` (named after the Wayland app_id) |
| Dolphin menu | `/usr/share/kio/servicemenus/privaclean-clean.desktop` |
| GNOME Files menu | `/usr/share/nautilus-python/extensions/privaclean.py` |

To reset settings: `rm ~/.config/privaclean/settings.json`.

## Uninstall

Uninstalling removes the program only. **Your files and the `.clean` copies PrivaClean wrote are never
touched**: they are ordinary files in your folders.

### 1. Remove the program

| Installed with | Remove with |
| --- | --- |
| Arch / CachyOS package (`pacman -U` or `makepkg -si`) | `sudo pacman -R privaclean` |
| Debian / Ubuntu `.deb` | `sudo apt remove priva-clean` |
| Fedora / openSUSE `.rpm` | `sudo dnf remove priva-clean` (openSUSE: `sudo zypper remove priva-clean`) |
| AppImage | delete the `.AppImage` file; if you added it to your menu with a tool, remove it there |

The package manager also removes the menu entry, the icons and the right-click items. Libraries that
were installed as dependencies (WebKitGTK…) stay, because other apps may use them; on Arch you can
remove unused ones with `sudo pacman -Rns privaclean` instead.

### 2. Remove your settings (optional)

These stay in your home folder so a reinstall keeps your preferences. To remove them too:
```bash
rm -rf ~/.config/privaclean ~/.local/share/com.privaclean.app
```

### 3. Check nothing is left (optional)

```bash
command -v privaclean                        # prints nothing when the program is gone
ls ~/.config/privaclean ~/.local/share/com.privaclean.app 2>/dev/null   # prints nothing when settings are gone
```

If KDE still shows the old menu entry for a moment, it disappears after the next login (or run
`kbuildsycoca6`).

## Desktop integration

* **Wayland-native.** The window's Wayland `app_id` is `com.privaclean.app`; the desktop file matches
  it, so Plasma shows the right icon in the task manager.
* **Right-click menu:** *Remove hidden info* (Turkish: *Gizli bilgileri temizle*) on JPEG, PNG, WebP,
  HEIC, AVIF, MP4, MOV,
  PDF, Word, Excel and PowerPoint files in Dolphin and GNOME Files, and on folders in Dolphin.
* **One window:** opening more files while PrivaClean is running adds them to the window that is
  already open.
* **Dialogs** go through the XDG Desktop Portal (Dolphin-style dialogs on KDE).
* **Offline:** PrivaClean makes no network connections.

## Troubleshooting

| Symptom | Fix |
| --- | --- |
| Blank/white window or `Error 71 (Protocol error)` on NVIDIA + Wayland | PrivaClean sets `WEBKIT_DISABLE_DMABUF_RENDERER=1` automatically when the NVIDIA driver is loaded under Wayland. On other GPUs try it by hand: `WEBKIT_DISABLE_DMABUF_RENDERER=1 privaclean` |
| No *Remove hidden info* in GNOME Files | Install `python-nautilus` (Arch), `python3-nautilus` (Debian/Ubuntu) or `nautilus-python` (Fedora), then run `nautilus -q` |
| No *Remove hidden info* in Dolphin right after install | Close and reopen Dolphin |
| Plain GTK dialogs instead of KDE ones | Install `xdg-desktop-portal-kde` and log out and in |
| `Failed to load module "appmenu-gtk-module"` in the terminal | Harmless GTK message |
