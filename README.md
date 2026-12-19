<div align="center">
  <img src="assets/logo.svg" alt="PrivaClean logo" width="112">
  <h1>PrivaClean</h1>
  <p><b>See what your photos, videos and documents say about you, and remove it before you share them.</b></p>
  <p>
    <a href="https://github.com/TNFX1/PrivaClean/releases"><img src="https://img.shields.io/github/v/release/TNFX1/PrivaClean?color=2f5bea&label=release" alt="Latest release"></a>
    <a href="https://tnfx1.github.io/#clean"><img src="https://img.shields.io/badge/website-tnfx1.github.io-2f5bea" alt="Website"></a>
  </p>
</div>

A phone photo can carry the exact place it was taken, the phone's model and serial number, and the
minute it was shot. A Word file or PDF can carry the author's name, the company, and how long it was
edited. PrivaClean shows that in plain words and removes it. Everything happens on your computer:
no account, no upload, no network use.

Part of the [PrivaApps](https://tnfx1.github.io) family with [PrivaBlock](https://github.com/TNFX1/PrivaBlock) and
[PrivaVault](https://github.com/TNFX1/PrivaVault).

<img src="docs/images/readme-clean.webp" width="100%" alt="PrivaClean removes hidden data from photos and videos: a checked photo showing its exact location, nearby town, phone make and model and the time it was taken">

<img src="docs/images/readme-before-after.webp" width="100%" alt="The same photo before and after cleaning: before, the location, phone and time are listed; after, the check finds nothing left">

## What it does

1. Drop files or a folder on the window, or right-click them in GNOME Files, Dolphin or Explorer
   and pick **Remove hidden info**.
2. Each file is checked. The findings are drawn as stations on a line, one colour per kind:
   where, device, when, who, apps, other.
3. Press **Clean**. By default you get a copy next to the original (`photo.clean.jpg`); you can
   also save into a folder, or replace the originals after a confirmation.
4. Every cleaned file is checked again. "Nothing left" is only shown when that second check is
   empty; anything that stayed is named.

Images are never re-encoded, so a cleaned photo looks exactly the same.

## What gets removed

| Format | Removed | Kept on purpose |
| --- | --- | --- |
| JPEG | EXIF (location, camera, serial numbers, times), XMP, IPTC, comments, maker notes, thumbnails | colour profile, orientation |
| PNG | `eXIf`, `tEXt`, `iTXt`, `zTXt`, `tIME` | colour and size chunks |
| WebP | EXIF, XMP | colour profile |
| HEIC, HEIF, AVIF | EXIF (location, camera, times), XMP, Content Credentials | the picture, rotation |
| MP4, MOV, 3GP | location, phone make and model, app, creation dates, title and comments, XMP | picture and sound |
| PDF | author, creator, producer, title, subject, keywords, dates, XMP, older saved revisions | page content |
| Word, Excel, PowerPoint | author, last editor, dates, revision, company, manager, template, editing time, custom properties; camera data in embedded pictures | the document itself |

**Shown, but not changed yet:** comments and tracked changes in Office files (with their authors'
names), hidden sheets, pictures inside PDFs, and GPS tracks recorded inside action-camera videos. PrivaClean
warns about them on that file.

**Not supported yet:** WebM and MKV videos. Password-protected files are reported as locked and left
alone, and so are digitally signed PDFs, because cleaning would break the signature. Files over 512 MB are skipped, except photos and videos in the HEIC/MP4 family: there only the
metadata is rewritten in place, so a video of any size is fine and is never re-encoded.

## Install

| System | Get it from [Releases](https://github.com/TNFX1/PrivaClean/releases) | Guide |
| --- | --- | --- |
| Arch Linux, CachyOS, Manjaro | `privaclean-…-x86_64.pkg.tar.zst`, then in that folder `sudo pacman -U ./privaclean-*.pkg.tar.zst` | [Linux](docs/LINUX_SETUP.md#arch-linux--cachyos--manjaro-recommended-native-package) |
| Debian, Ubuntu 22.04+, Mint | `PrivaClean_…_amd64.deb`, then `sudo apt install ./PrivaClean_*_amd64.deb` | [Linux](docs/LINUX_SETUP.md#debian--ubuntu-2204--linux-mint) |
| Fedora, openSUSE | `PrivaClean-….x86_64.rpm`, then `sudo dnf install ./PrivaClean-*.x86_64.rpm` | [Linux](docs/LINUX_SETUP.md#fedora--opensuse) |
| Any Linux | `PrivaClean_…_amd64.AppImage`, then `chmod +x` and run it | [Linux](docs/LINUX_SETUP.md#appimage-any-distro) |
| Windows 10 / 11 | `PrivaClean_…_x64-setup.exe` (installer, no admin rights) or `PrivaClean-Portable-….exe` | [Windows](docs/WINDOWS_SETUP.md) |

Run the commands in a terminal opened in the folder you downloaded the file to. The guides cover
optional extras (the GNOME Files right-click menu needs `nautilus-python`), where settings are kept,
updating, SmartScreen on Windows and troubleshooting.

After installing, right-click a photo or document in Dolphin, GNOME Files or Windows Explorer and
choose **Remove hidden info**, or open PrivaClean from the app menu and drop files on the window.

### Command line (Linux)

```
privaclean scan <files...>                show hidden data
privaclean clean [--in-place] <files...>  write name.clean.ext copies (or replace the files)
```

Exit status: 0 all clean, 1 some files failed or kept data, 2 usage.

## Uninstall

Full steps, including how to check nothing is left: [Linux](docs/LINUX_SETUP.md#uninstall),
[Windows](docs/WINDOWS_SETUP.md#uninstall).

Uninstalling removes the program only. Your files and the `.clean` copies PrivaClean wrote are ordinary files and stay where they are.

**1. Remove the program**

| Installed with | Remove with |
| --- | --- |
| Arch / CachyOS package | `sudo pacman -R privaclean` |
| Debian / Ubuntu `.deb` | `sudo apt remove priva-clean` |
| Fedora / openSUSE `.rpm` | `sudo dnf remove priva-clean` (openSUSE: `sudo zypper remove priva-clean`) |
| AppImage | delete the `.AppImage` file |
| Windows installer | *Settings → Apps → Installed apps* → **PrivaClean** → **⋯ → Uninstall** |
| Windows portable | delete `PrivaClean-Portable-….exe` |

The packages also remove the menu entry, the icons and the right-click items in GNOME Files and Dolphin.

**2. Remove your settings (optional)**

Linux:
```bash
rm -rf ~/.config/privaclean ~/.local/share/com.privaclean.app
```
Windows (PowerShell):
```powershell
Remove-Item -Recurse -Force "$env:APPDATA\PrivaClean", "$env:LOCALAPPDATA\com.privaclean.app" -ErrorAction SilentlyContinue
```

## Build from source

Needs Rust 1.90+ and, on Linux, WebKitGTK 4.1 (`libwebkit2gtk-4.1-dev` / `webkit2gtk-4.1`).

```
cargo install tauri-cli --version "=2.12.4" --locked
cd src-tauri && cargo tauri build
```

### Tests

```
cargo test --workspace                           # core: every format, robustness, CLI, settings
node --test tests/ui/ui.test.js                  # UI strings, labels, no innerHTML / inline styles
python3 -m unittest tests/packaging/test_nautilus.py
```

The core is also fuzzed weekly (`fuzz/`, `.github/workflows/fuzz.yml`).

## Project layout

- `crates/privaclean-core` — reading and cleaning each format (`scan`, `clean`)
- `src-tauri` — the app: commands, settings, CLI
- `ui` — the window (static HTML/CSS/JS, strict CSP)
- `packaging` — desktop entry, right-click menus, Arch package, Windows installer hooks

## Credits

Town names come from [GeoNames](https://www.geonames.org/) (CC BY 4.0), see
`crates/privaclean-core/data/NOTICE`. Font: [IBM Plex Sans](https://github.com/IBM/plex)
(SIL OFL 1.1).

## Türkçe

Türkçe tanıtım ve indirme sayfası: [tnfx1.github.io/tr.html](https://tnfx1.github.io/tr.html#clean)

PrivaClean, fotoğraf, video ve belgelerinin senin hakkında ne söylediğini sade bir dille gösterir ve
paylaşmadan önce siler: fotoğrafın çekildiği yer, hangi telefonla ve ne zaman çekildiği, bir
belgeyi kimin yazdığı, hangi şirkette hazırlandığı. Her şey bilgisayarında olur; hesap yok, yükleme
yok, internet kullanılmaz.

<img src="docs/images/readme-tr-clean.webp" width="100%" alt="PrivaClean fotoğraf ve videolardaki gizli bilgiyi siler: kontrol edilen bir fotoğrafın tam konumu, yakındaki şehir, telefon markası ve modeli ve çekildiği zaman">

Dosyaları pencereye bırak ya da dosya yöneticisinde sağ tıklayıp **Gizli bilgileri temizle**'yi seç.
Varsayılan olarak orijinalin yanına `foto.clean.jpg` gibi bir kopya yazılır. Temizlenen her dosya
yeniden kontrol edilir; "hiçbir şey kalmadı" yalnızca bu kontrol boş çıkarsa gösterilir. Fotoğraflar
yeniden sıkıştırılmaz, görüntü aynı kalır.

Desteklenenler: JPEG, PNG, WebP, HEIC, AVIF, MP4, MOV, PDF, Word, Excel, PowerPoint. Videolar yeniden
sıkıştırılmaz; boyutları ne olursa olsun yalnızca gizli bilgileri silinir. E-imzalı PDF'lere
dokunulmaz, çünkü temizlemek imzayı bozar.

<img src="docs/images/readme-tr-before-after.webp" width="100%" alt="Aynı fotoğraf temizlikten önce ve sonra: önce konum, telefon ve zaman görünüyor; sonra kontrol hiçbir şey bulmuyor">

**Kurulum:** [Releases](https://github.com/TNFX1/PrivaClean/releases) sayfasından sistemine uyan
dosyayı indir. Arch/CachyOS: `sudo pacman -U ./privaclean-*.pkg.tar.zst`; Ubuntu/Mint:
`sudo apt install ./PrivaClean_*_amd64.deb`; Fedora: `sudo dnf install ./PrivaClean-*.x86_64.rpm`
(komutları dosyanın indiği klasörde açtığın terminalde çalıştır). Windows'ta `…_x64-setup.exe`
yönetici izni istemeden kurar; "Bilgisayarınız korundu" uyarısında **Ek bilgi → Yine de çalıştır**.
Ayrıntılar: [Linux](docs/LINUX_SETUP.md), [Windows](docs/WINDOWS_SETUP.md).

## License

MIT, see [LICENSE](LICENSE).
