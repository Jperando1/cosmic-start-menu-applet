# Start Menu for COSMIC

This fork adds new features including tile folders, more tile theming options, searchable settings, US/UK English localization (favorite vs favourite, color vs colour) and various bugfixes, especially related to the tile system. These changes were tested on Pop!_OS 26.04 LTS, so some features may not behave as expected on other distros. I think nearly all relavent functionality of the Windows 10 start menu has been implemented.

Known issue: When using a monitor with fractional scaling enabled with frosted/glassy rounded windows, 
some transparent pixels appear on the corners. This may be an upstream Cosmic issue. It is usually not
very noticeable (See screenshots).

A Windows 10-style Start menu for the [COSMIC desktop](https://system76.com/cosmic),
built as a panel applet. Styled entirely by COSMIC's own Appearance settings —
light and dark mode, accent colour, roundness and frosted glass all follow
what you've set.

**Status: alpha.** Day-to-day usable; the config file is TOML and may
occasionally gain a new field.

![Start menu](docs/screenshot.png)

**Fork Changes:**
![Tile folders](docs/FolderOpened.png)

A short demo (search, keyboard navigation, animated tile) is in
[`docs/demo.mp4`](docs/demo.mp4).

## Features

- **Instant open.** A resident process is pre-warmed at login, so the menu
  appears in a frame and never gets stuck "loading apps".
- **Fade and rise.** Opens with a short fade-in while rising into place, and
  reverses on close.
- **Keyboard-driven.** Type to search, ↑ ↓ to pick a result, Enter to launch.
  Tab moves between the side rail, the app list and the tile grid; arrow keys
  walk whichever one you're in. A plain letter in the list jumps to that
  section.
- **Three app views.** A–Z, by category, or by the folders you made in
  COSMIC's App Library.
- **Tiles with brand colours.** Each tile picks its own fill from the app's
  icon, like a Windows live tile. Turn it off in Settings.
- **Tile folders with contained app icon.** App folders can be created in
  tile-edit mode where the first 4 added apps will show as the folder tile.
- **Picture and GIF tiles.** Point a tile at an image or an animated GIF.
  Right-click a tile for motion options: loop, play once, or only animate
  while highlighted. The icon is hidden by default when a picture is set.
- **Pinned, favourites or recent.** The right column shows one of three:
  your pinned tile groups, your dock favourites as a plain grid, or your
  recently-launched apps.
- **Side rail.** Account picture, Files, Settings and Power (lock, log out,
  sleep, restart, shut down). Log out, restart and shut down use COSMIC's
  own confirmation dialog.
- **Follows your theme.** Appearance settings drive everything visual.
  Nothing is hard-coded. The one exception is the tile *finish* (frosted,
  solid, outline, accent), which is the menu's own setting.

## Install

### From source

Requires Rust (stable), `just`, and the usual COSMIC build dependencies.
On Arch:

```sh
sudo pacman -S rust just libxkbcommon wayland
```

Then:

```sh
git clone https://github.com/jjnuthuagen/cosmic-start-menu-applet.git
cd cosmic-start-menu-applet
just install
```

That installs the binary and both desktop entries to `~/.local`. Add
**Start Menu** in **Settings → Desktop → Panel → Configure applets**.

To install system-wide instead:

```sh
sudo just prefix=/usr install
```

### Bind to the Super key

The menu is a layer-surface popup, so Super needs a custom keyboard shortcut:

**Settings → Input Devices → Keyboard → Custom Shortcuts**, add:

```
~/.local/bin/cosmic-start-menu-applet --toggle
```

Bind it to Super (`Super_L`). Press Super and the menu opens.

## Using it

- **Open:** click the panel button, or press Super.
- **Search:** just start typing. For web searches, if enabled, prefix 
  the search with "gs" or "google"
- **Right-click an app** in the list for pin / "add to favourites" / app
  actions. Right-click a tile to unpin or rename it.
- **Edit a tile group:** choose **Edit** above the tiles. While editing,
  right-click a tile for colour, picture, resize, and move-to-group options.
  The neutral tile finish stays grey in dark mode and becomes a soft
  grey-white in light mode; the same colour is available as a per-tile swatch.
  Drag a tile onto another tile to swap them, onto a folder to add an app, or
  into a group's blank area to move it there. Click a tile and then a target
  to move it without dragging.
- **Tile folders:** while editing, right-click blank space in a tile group
  and choose **Add folder**. The folder appears in that group. Pick an app
  tile first to create it with that app, or pick an app and tap an existing
  folder to move it inside.
  Right-click a folder to rename it or remove it while keeping its apps pinned.
- **Media controls:** while editing, right-click blank space in a tile group
  and choose **Add media controls**. The Wide tile controls the active
  MPRIS-compatible player and shows its track details; local album artwork is
  shown when available. Right-click the tile to remove it.
- **Settings:** open the menu and click on the **Start Menu Settings** icon on 
  the left rail. You can also run `cosmic-start-menu-applet --settings`.
  In **General**, the panel button can use an installed icon name or a PNG,
  JPEG, WebP, BMP, or GIF image selected from disk.

## Config

Config lives at `~/.config/cosmic-start-menu-applet/config.toml`. Most
things have a Settings UI; the file is TOML and safe to hand-edit. See
the comment block at the top for every key.

Set a tile picture:

```toml
[[group.tiles]]
app = "com.anthropic.Claude"
size = "wide"
image = "/path/to/picture.gif"
motion = "loop"    # loop | once | on_highlight
```

An animated GIF plays while the menu is open. The app icon is hidden by
default when a picture is set — right-click the tile and tick **icon over
image** to put it back.

## Building

```sh
just build        # cargo build --release
just verify       # fmt + clippy + tests, what CI runs
just restart      # cycle the panel applet to reload a fresh install
```

The CI workflow in `.github/workflows/build.yml` runs the same checks on
every push and pull request.

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md) for how to build, test and open an
issue or pull request.

## License

Dual-licensed under the Apache License 2.0 and the MIT License. Pick
whichever you prefer; the two LICENSE files have the terms.
