# Nautilus (GNOME Files) right-click menu for PrivaClean: "Remove hidden info" on supported
# files and on folders. Needs nautilus-python; installed to /usr/share/nautilus-python/extensions/.
# It only starts `privaclean <paths>`, which opens the app (or the running window) with them.
import locale
import os
import subprocess

try:
    from gi.repository import GObject, Nautilus
except ImportError:  # unit tests run without nautilus-python
    GObject = Nautilus = None

TURKISH = (locale.getlocale()[0] or "").startswith("tr")
LABEL = "Gizli bilgileri temizle" if TURKISH else "Remove hidden info"
EXTENSIONS = {".jpg", ".jpeg", ".png", ".webp", ".heic", ".heif", ".avif", ".mp4", ".m4v", ".mov", ".3gp", ".pdf", ".docx", ".xlsx", ".pptx"}


def supported(paths):
    """The selection the menu acts on: folders plus files PrivaClean can clean."""
    return [p for p in paths if os.path.isdir(p) or os.path.splitext(p)[1].lower() in EXTENSIONS]


def _launch(_item, paths):
    subprocess.Popen(["privaclean", *paths], start_new_session=True,
                     stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)


if Nautilus is not None:
    class PrivaCleanMenu(GObject.GObject, Nautilus.MenuProvider):
        # Nautilus 43+ passes (files); older versions pass (window, files).
        def get_file_items(self, *args):
            paths = [f.get_location().get_path() for f in args[-1]]
            if not paths or None in paths:  # remote or virtual locations
                return []
            picked = supported(paths)
            if not picked:
                return []
            item = Nautilus.MenuItem(name="PrivaClean::clean", label=LABEL, icon="privaclean")
            item.connect("activate", _launch, picked)
            return [item]
