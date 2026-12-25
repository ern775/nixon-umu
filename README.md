# nixon-umu

nixon-umu is a prefix manager and game launcher, with a multiple-game per prefix design.

## Features

- Simple command-subcommand structure for operations
- Shortcuts for games and prefixes for those shortcuts with shortcut-level and prefix-level configurations (shortcuts inherit and can override options from prefixes)
- Bare `nixon-umu` to pick and launch shortcuts from any prefix
- `nixon-umu <path-to-exe>` for quick-running random executables you found on fishy websites
- Easy to set environment variables for shortcuts and prefixes with `env.` plus tab, auto-fetched from chosen proton
- Simple options for toggling commonly used variables (example: mangohud, wayland, force-igpu and more)
- Auto-fetched game-ids for painless protonfixes with name matching based on executable name
- Easy to read nix style config file (Yes, it is very easy to read)

## Quick start

Run an executable:

```sh
nixon-umu exec /path/to/game.exe # Automatically creates the prefix and downloads proton (You can also omit "exec")
```

Save it as a shortcut:

```sh
nixon-umu shortcut add name=game1 exe=/path/to/game.exe # Press tab to auto-complete everything (except the name, sadly)
nixon-umu run game1
```

Run `nixon-umu` with no arguments to quick-pick a shortcut.

### Usage

Arguments after `--` are passed to the game.

```sh
nixon-umu run game1 -- -fullscreen
nixon-umu run game1 --dry-run # Show launch command
nixon-umu exec /path/to/game.exe prefix=test proton=GE-Proton
```

### Shortcuts

```sh
nixon-umu shortcut list
nixon-umu shortcut show game1 # Shortcut details
nixon-umu shortcut set game1 prefix=test args="-windowed -novid" env.WINE_CANONICAL_HOLE=1
nixon-umu shortcut unset game1 env.WINE_CANONICAL_HOLE
nixon-umu shortcut rename game1 game2
nixon-umu shortcut remove game2
```

### Prefixes

```sh
nixon-umu prefix add name=test
nixon-umu prefix set test env.WINE_CANONICAL_HOLE=1
nixon-umu prefix show test # Prefix details
nixon-umu prefix list
nixon-umu prefix default test # Set quick-run default prefix
```

There is no option to delete prefixes, just delete the directories yourself if you want to delete them.

### Proton

nixon-umu doesn't fully manage protons, it only auto-downloads common ones if needed. Use [protonup-qt](https://github.com/DavidoTek/ProtonUp-Qt) or other similar tools if you want to manage protons properly. 

```sh
nixon-umu proton list
nixon-umu prefix set test proton=GE-Proton
nixon-umu proton default GE-Proton # Set quick-run default proton
```

### Options

Options are named toggles for common environment variables. They can be set on a prefix or a shortcut.

| Option                        | Variable                                     | Effect                                   |
| ----------------------------- | -------------------------------------------- | ---------------------------------------- |
| `force-igpu`                  | `MESA_VK_DEVICE_SELECT_FORCE_DEFAULT_DEVICE` | Render on the iGPU                       |
| `wayland`                     | `PROTON_ENABLE_WAYLAND`                      | Native Wayland instead of XWayland       |
| `hdr`                         | `PROTON_ENABLE_HDR`                          | HDR (needs `wayland`)                    |
| `mangohud`                    | `MANGOHUD`                                   | MangoHud overlay                         |
| `winedebug=<value>`           | `WINEDEBUG`                                  | Wine debug channels                      |
| `vkd3d-feature-level=<level>` | `VKD3D_FEATURE_LEVEL`                        | `11_0`, `11_1`, `12_0`, `12_1` or `12_2` |

```sh
nixon-umu prefix use test mangohud wayland
nixon-umu shortcut use game1 mangohud=off
nixon-umu shortcut drop game1 mangohud
```

### Game IDs

When you add a shortcut in a terminal without `game-id=`, nixon-umu searches the umu database shipped with Proton. This needs a downloaded Proton, so run a game once first.

```sh
nixon-umu shortcut game-id add game1
nixon-umu shortcut game-id update game1 "other title"
nixon-umu shortcut game-id delete game1
```

### Configuration

The config lives at `~/.config/nixon-umu/config.nix`. Edit it with `nixon-umu edit`.

## Installation

Runtime requirements for nixon-umu:

- [umu-launcher](https://github.com/Open-Wine-Components/umu-launcher)
- [mangohud](https://github.com/flightlessmango/MangoHud) not really needed, it just exists as an option

### Nix

For simple running:

```bash
nix run github:ern775/nixon-umu
```

### NixOS

To install on your system, add this to your flake inputs:

```nix
{
  inputs = {
    nixon-umu.url = "github:ern775/nixon-umu";
  };
  outputs = { ... };
}
```

And in your config, add this to your system packages:

```nix
{
  inputs,
  ...
}:
{
  environment.systemPackages = [
    inputs.nixon-umu.packages.x86_64-linux.default
  ];
}
```

### Other Systems

Without nix, use cargo to install it

```sh
cargo install --git https://github.com/ern775/nixon-umu
```

## Building and Development

```sh
nix develop
cargo build
```

## Acknowledgments
- [Nero-umu](https://github.com/SeongGino/Nero-umu): The main inspiration for this project as well as for the name.
- [umu-launcher](https://github.com/Open-Wine-Components/umu-launcher): I mean the whole project depends on it.
