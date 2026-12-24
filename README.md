# SnITCH - Snes Input Tracking Controller HUD

![image info](images/snes_controller.png)

Displays your SNES input reading directly from the console data.
SnITCH reads controller state from SNES memory via a usb2snes device; it does
not connect directly to a controller.
Built in Rust with [GPUI](https://www.gpui.rs/).

Completely compatible with the [RetroSpy](https://retro-spy.com) Skin format for Super Nintendo controllers.

Note: the USB handling of the FxPax/Sd2Snes has up to five frames of jitter at all times.
If you want an input display that is more accurate than that, you'll need a hardware device like a RetroSpy.

## Requirements

### Software

- [QUsb2Snes](https://skarsnik.github.io/QUsb2snes/) or [SNI](https://github.com/alttpo/sni)
- Sd2Snes or FxPak Pro for original hardware

NOTE: Tested working with

- [snes9x-emunwa](https://github.com/Skarsnik/snes9x-emunwa)
- [bsnes-plus](https://github.com/black-sliver/bsnes-plus.git) but NOT with the Default layout.

### Skins

> [!WARNING]
> Snitch won't start without finding skins to load!

Retrospy compatible skins.

You can find great skins here:

- <https://github.com/developwisely/squabbler-retrospy-nintendospy-skins>
- <https://proximitysound.itch.io/skins>

## Installation

Download SnITCH from the [latest GitHub release](https://github.com/ChTPwner/SnITCH/releases/latest).

The file names below apply to releases after v1.0.0. Releases up to v1.0.0 use
`amd64` instead of `x86_64` and ship macOS binaries rather than DMGs.

### Windows

1. Download `SnITCH-windows-x86_64.exe`.
2. Move the executable to a permanent location, such as `C:\Program Files\SnITCH\`, if desired.
3. Start `SnITCH-windows-x86_64.exe`.

Windows SmartScreen or antivirus software may warn about an unsigned executable.
Only continue if you downloaded the file from the official release link above.

### macOS

1. Download `SnITCH-arm64.dmg` (Apple Silicon only; Intel Macs are not supported).
2. Open the DMG file and drag `SnITCH.app` into `/Applications`.
3. Copy the settings template files included to where you want them to be
4. Update the templates with your personal configuration. [Section Title](#configuration)
5. Start SnITCH from `/Applications` or Launchpad.

The macOS release is ad-hoc signed but not notarized.
If Gatekeeper blocks the app, open **System Settings > Privacy & Security**, allow SnITCH to run, and then open it again.

### Linux

#### Flatpak (not published yet)

The Flatpak repository is not online yet, so the commands below will fail until
it is. Use the Arch package or the direct binary in the meantime.

Add the official SnITCH repository and install the application:

```sh
flatpak remote-add --if-not-exists snitch https://ChTPwner.github.io/SnITCH/snitch.flatpakrepo
flatpak install snitch io.github.ChTPwner.SnITCH
```

Launch SnITCH from your desktop application's menu or run:

```sh
flatpak run io.github.ChTPwner.SnITCH
```

Update the application together with your other Flatpak packages:

```sh
flatpak update
```

#### Arch Linux

Install the [AUR package](https://aur.archlinux.org/packages/snitch-input-display) with an AUR helper, for example:

```sh
yay -S snitch-input-display
```

The package update workflow starts when a version tag is created.
It waits for the `SnITCH-linux-x86_64` release asset before publishing.
Prerelease tags such as `v1.0.1-rc2` are published with an Arch-compatible package version (`1.0.1rc2`).
Repository maintainers must configure the `AUR_SSH_PRIVATE_KEY` Actions secret with an authorized SSH key.

#### Direct binary

1. Download `SnITCH-linux-x86_64`.
2. Mark it as executable and run it:

```sh
chmod +x SnITCH-linux-x86_64
./SnITCH-linux-x86_64
```

### Configuration File

A configuration file named "settings.toml" at this location (see below for details):

- Windows: %localappdata%\SnITCH\
- MacOS: $HOME/Library/Application Support/SnITCH
- Linux: $HOME/.config/SnITCH

### Log File

SnITCH writes its log to `SnITCH.log` in the same application configuration directory:

- Windows: `%localappdata%\SnITCH\SnITCH.log`
- MacOS: `$HOME/Library/Application Support/SnITCH/SnITCH.log`
- Linux: `$HOME/.config/SnITCH/SnITCH.log`

You can use a custom log location by setting `log_path` in `settings.toml`:

```toml
log_path = '/path/to/SnITCH.log'
```

<a id="configuration"></a>

## Configuration

If no configuration file is found at startup, files with bogus values at the locations above will be created, and exit.

It will not work until all is correct in the configuration file.

Paths must be in between single quotes

```toml
[controller]
# input_config_path: Path to read for input memory addresses (you can copy paste the contents of )
input_config_path = 'D:\Documents\SnITCH\inputs_addresses.json'
layout = "Default"

[skin]
# skins_path: Folder where all your Retrospy skins are stored
# skins_path = '/home/example/Documents/squabbler-retrospy-nintendospy-skins/skins'
skins_path = 'C:\Users\example\Documents\squabbler-retrospy-nintendospy-skins\skins'
# skins_name: Folder name of the skin you want to use
skin_name = "snes-super-famicom-squabbler"
# skin_background: optional <background name> to use, found in the skin's xml file.
# Defaults to the first background of the skin.
# ex: <background name="Black" image="input-display-overlay-famicom.png" />
skin_background = "Black"

# the usb2snes parameters are not required,
# but can be used to connect to a non localhost usb2snes endpoint
[usb2snes]
address = "127.0.0.1"
port = 23074

```

[Settings file example can be found here](./confs/settings.toml)

If SnITCH cannot load the settings file or open the configured log file, the
error is written to `SnITCH.log` in the default location above.

SnITCH displays a connection status when the usb2snes service is unavailable,
stops responding, or has no usb2snes device attached, and retries automatically.
If controller memory cannot be read, check the device and selected layout; an
attachment alone does not guarantee that the layout's addresses are supported.

## Keyboard shortcurts (aka. Your introduction to vim motions... :D)

- j = select next entry in the layouts from the controller config file
- k = select previous entry in the layouts from the controller config file
- h = select the previous available retroskin
- l = select the next available retroskin
- b = select the next available background for your chosen Retroskin
- Esc = quit

Skins are drawn at their native pixel size, regardless of the display scaling.

Skins that fail to load are skipped, with the reason written to the log file.
An on-screen error stays visible until the next shortcut.

> [!WARNING]
> Changing skin under Wayland is buggy and might not work as expected.

## Game List Working with the Defaults layout

You should try with the Default Layout if you're on the Sd2Snes/FxPakPro. It will NOT work with an emulator
The F90718 address doesn't work on emulator.

If not working, you can try to figure it out with an Emulator like Bizhawk

- Aladdin
- Axelay
- Castlevania Dracula X
- Contra 3
- Double Dragon V
- F-Zero
- Fatal Fury 1, 2, Special
- Final Fight 1, 2 and Guy (Not Final Fight 3)
- Illusion of Gaia
- Killer Instinct
- Lufia II - Rise of the Sinistrals
- Lufia, The Fortress of Doom
- Mortal Kombat 1, 3 (Not 2)
- NBA JAM (included Tournament Edition)
- NBA Live 95, 96, 97, 98
- NBA Showdown
- Secret of Mana
- Super Castlevania IV
- Super Ghouls n'Ghosts
- Super Mario Kart
- Super Mario World
- Super Metroid
- The Blues Brothers
- The Legend of Zelda: A Link to the Past
- The Lion King
- SMZ3 Randomizers
- ...

This list is in no way complete.
Please tell me games that also work so I can add them to the list or if you figure out other layouts

Will not work with Super FX and SA-1 games. (Star Fox, Yoshi's Island...).

For Super Metroid on an emulator, try the "Super Metroid Emu" layout, including
for hacks. Add it to your controller config if it is missing (see the example
file below), then select it with `j` or `k`.

### Controller config file

The controller config file must be in the json format

```json
{
    "layouts": {
        "Default": {
            "address_low": "F90718",
            "address_high": "F90719"
        },
        "Super Mario World": {
            "address_low": "F50DA4",
            "address_high": "F50DA2"
        },
        "Ninja Gaiden Trilogy": {
            "address_low": "F5127A",
            "address_high": "F5127B"
        }
    }
}
```

You can add addresses to the file for your game if needed.
The RAM Search tools of Bizhawk are great to find the values.

[Example file here](./confs/Defaults.json)

## TROUBLESHOOTING

Make sure all paths and info are correct in the configuration file.

## Credits

[Skarsnik](https://github.com/Skarsnik)

<https://github.com/developwisely/squabbler-retrospy-nintendospy-skins>

GNU GPLv3
