# Set up headless Blender + MPFB + the CC0 MakeHuman assets that make.py uses.
#
#   python3 tools/makehuman/install.py
#
# Needs Python 3.13 (for the bpy wheel) and network access to pypi.org,
# extensions.blender.org and files.makehumancommunity.org.
import json, os, subprocess, sys, urllib.request, zipfile

VENV = os.environ.get("FSW_BPY_VENV", "/tmp/bpyenv")
CACHE = os.environ.get("FSW_MH_CACHE", "/tmp/fsw-makehuman-downloads")
BLENDER = "5.3"
MPFB = "2.0.18"
# Only CC0 packs: everything that ends up in the game's files is CC0.
PACKS = ["makehuman_system_assets", "skins01", "shirts01", "pants01"]
DATA = os.path.expanduser(f"~/.config/blender/{BLENDER}/extensions/.user/user_default/mpfb/data")


def fetch(url, path):
    if not os.path.exists(path):
        print("download", url)
        urllib.request.urlretrieve(url, path)
    return path


os.makedirs(CACHE, exist_ok=True)
python = os.path.join(VENV, "bin", "python")
if not os.path.exists(python):
    subprocess.run(["python3.13", "-m", "venv", VENV], check=True)
subprocess.run([python, "-m", "pip", "install", "-q", "bpy==5.3.1", "numpy"], check=True)

catalogue = json.load(urllib.request.urlopen("https://extensions.blender.org/api/v1/extensions/"))
entry = next(e for e in catalogue["data"] if e["id"] == "mpfb" and e["version"] == MPFB)
archive = fetch(entry["archive_url"], os.path.join(CACHE, f"mpfb-{MPFB}.zip"))
script = f"""
import bpy
bpy.ops.extensions.package_install_files(filepath={archive!r}, repo="user_default", enable_on_install=True)
bpy.ops.wm.save_userpref()
"""
subprocess.run([python, "-I", "-c", script], check=True)

os.makedirs(DATA, exist_ok=True)
for pack in PACKS:
    path = fetch(f"https://files.makehumancommunity.org/asset_packs/{pack}/{pack}_cc0.zip", os.path.join(CACHE, pack + ".zip"))
    with zipfile.ZipFile(path) as z:
        z.extractall(DATA)
print("ready: python3 tools/makehuman/make.py (players), python3 tools/makehuman/crowd.py (front-row fans)")
