# Steam Cloud saves

The game needs no Steam code for cloud saves. Steam's Auto-Cloud
copies the save files when the game starts and after it closes, and the game
already writes everything Steam needs in one place.

## Where the saves are

All careers live under the game's data folder, in `careers/`:

| System | Folder |
| --- | --- |
| Windows | `%APPDATA%\com.footballsimworld.app\careers` |
| macOS | `~/Library/Application Support/com.footballsimworld.app/careers` |
| Linux and Steam Deck | `~/.local/share/com.footballsimworld.app/careers` |

Each career has a main save `careers/<name>.fsw` with a small `<name>.json`
beside it, and a folder `careers/<name>/` for its named slots and autosaves
(each again a `.fsw` and a `.json`). The game writes a save to a `.tmp` file
first and renames it when done, so the patterns below never pick up a half
written file. It also autosaves when the window closes, before Steam uploads.

Keep everything else in the data folder out of the cloud. It holds files that
belong to one computer: downloaded AI and voice models (several gigabytes),
image studio output, logs, interface layout and the save options.

## Steamworks settings (done by the account owner)

In Steamworks, open the app's **Steam Cloud** settings:

1. Turn Steam Cloud on and set the quotas. A new top-division career saved
   after three match days is about 5 MB (the frozen test save in
   `crates/fsw-core/tests/fixtures/saves/`); saves grow as seasons pass.
   Each career keeps its main save, up to the chosen number of autosaves
   (three by default) and any named slots, two files each. Measure the
   `careers` folder after a few seasons and set the byte quota well above
   that for several careers.
2. Add two Auto-Cloud root paths, both with Root `WinAppDataRoaming`,
   Subdirectory `com.footballsimworld.app/careers`, OS `[All OSes]` and
   Recursive ticked:
   - Pattern `*.fsw`
   - Pattern `*.json`
3. Add root overrides for the same root:
   - OS `MacOS`, New Root `MacAppSupport`
   - OS `Linux + SteamOS`, New Root `LinuxXdgDataHome`

   Leave Add/Replace Path empty, so the subdirectory stays
   `com.footballsimworld.app/careers` on every system.
4. Save, then **Publish**. Settings do nothing until they are published.

Test it on two computers with the same Steam account: start a career on one,
save and quit, then start the game on the other and check the career is in
Load Game.

## If the app id ever changes

The folder name comes from `identifier` in `src-tauri/tauri.conf.json`. Changing
it moves every player's data folder, so the Auto-Cloud subdirectory above must
change with it. At start-up the game moves the folder of the other id it has
used (`OLD_APP_ID` in `src-tauri/src/lib.rs`) to the current one when the
current one is empty; see `adopt_old_data_dir` in `src-tauri/src/diagnostics.rs`.
