# Iron Frontier: Unmanned Era

Original modern-warfare RTS built with Rust + Bevy 0.20 (single-player vs AI or two-player LAN, cross-platform).
All factions, buildings, weapons, maps, art and sound effects are original; nothing is copied from
Red Alert or any other commercial RTS.

## Run

```bash
cargo run
```

Desktop entry is just `rts_game::run()`; the same library exposes the mobile entry point.

## Main menu

The first screen has four entries, and every change is saved to
`~/.iron_frontier/settings.json` (override the folder with `RTS_CONFIG_DIR`):

- **START GAME** — launches immediately with the saved configuration.
- **SERVER SETTINGS** — `SINGLE PLAYER`, `LAN HOST` or `LAN JOIN` (editable host IP, TCP port 47600).
- **GAME SETTINGS** — difficulty (Easy / Normal / Hard), theater (4 maps), faction, game speed
  (0.5x / 1.0x / 1.5x / 2.0x).
- **DISPLAY SETTINGS** — windowed / fullscreen / borderless, resolution (1024×640 – 2560×1440),
  render quality (MSAA off / 2x / 4x).

## LAN multiplayer

1. Both machines run the same build on the same LAN.
2. Host: `SERVER SETTINGS → LAN HOST → START GAME`. The host waits on TCP port 47600.
3. Client: `SERVER SETTINGS → LAN JOIN`, enter the host's IP address, then `START GAME`.
4. The match uses the host's theater, difficulty and speed; the client plays the opposite faction.
   Both peers run the deterministic fixed-point simulation in lockstep and exchange commands over
   TCP with a 10-tick input delay (`src/net.rs`).

## Gameplay

1. Pick one of **four 72×40 theaters** and one of **two asymmetric factions** in `GAME SETTINGS`.
2. You start with a **Base Vehicle (MCV)** in the west. Select it and press **Space** (or click
   `DEPLOY SELECTED MCV`) to unfold it into a **Command Center**.
3. Use the construction panel to place buildings within **10 cells** of the Command Center:
   Power Plant, Ore Refinery, Arms Factory, War Factory, Drone Works, Compute Center, Robotics Lab,
   Radar Station, Air Defense, EW Station. Buildings cost credits and take time to build.
4. **Refineries** spawn autonomous mining drones that harvest ore fields and return credits.
   Credits, power and compute are tracked in the top bar.
5. Use the production panel to queue units (5 per queue). Each producer needs its building, and
   advanced units need tech buildings (e.g. EW Vehicle requires a Compute Center).
6. Destroy the enemy Command Center / MCV to win. Lose yours and the battle ends.

### Two asymmetric factions

| | BLUE SHIELD DEFENSE | RED FORGE SYNDICATE |
|---|---|---|
| Doctrine | Networked precision, orbital uplink | Heavy saturation, salvage economy |
| Bonus | +20% weapon range while the Command Center, power and compute are online | Destroyed enemies refund 20% of their cost as salvage credits |
| Structures | Standard | Reinforced (+15% HP); Command Center has a defensive autocannon |
| Signature units | Stealth Strike UAV, EW Vehicle, Laser AA | Swarm drones, loitering munitions, composite armor |

### Units

Exo Squad · FPV Cell · Composite MBT (active protection) · Laser AA · Box Rocket Artillery ·
Stealth Strike UAV · EW Vehicle (full-spectrum jammer) · Recon Drone · Swarm Drone ·
Loitering Munition · Robot Dog · Humanoid · Mining Drone · Base Vehicle.

All combat math uses `fixed::types::I32F32` and integer ticks; pathing is a deterministic BFS
**flow field** (`src/flow_field.rs`) shared by every unit in a move group.

## Controls

- **LMB** select a unit/building, drag to box-select, **Shift** add to selection
- **RMB** move / attack-move selected units; cancel building placement
- **WASD / arrows** pan camera, **mouse wheel** zoom (7×–24×)
- **Space** deploy selected MCV, **Esc** cancel placement / deselect
- Menu: `START GAME` uses saved settings; `Esc` returns to the title page from any sub-menu

## Sound

`tools/generate_audio.py` synthesises every WAV in `assets/audio/` procedurally — no third-party
samples. Rerun it with `python3 tools/generate_audio.py` to regenerate the set.

## Structure

```
rts_game/
├── Cargo.toml            crate-type = ["staticlib", "cdylib", "rlib"], bevy 0.20
├── src/
│   ├── main.rs           desktop entry -> rts_game::run()
│   ├── lib.rs            shared entry point / plugin wiring
│   ├── model.rs          factions, maps, buildings, units, weapons
│   ├── flow_field.rs     BFS flow field + cache
│   ├── game.rs           simulation, economy, production, combat, AI, win state
│   ├── ui.rs             title screen, settings pages, HUD, input, camera, overlays
│   ├── settings.rs       persistent server / game / display settings (JSON)
│   ├── net.rs            TCP LAN lockstep (host + client)
│   └── audio.rs          procedural sound effect playback
├── assets/audio/         generated WAV effects + ambient loop
├── tools/generate_audio.py
└── mobile/               Android manifest + iOS XcodeGen project spec
```

## Tests

```bash
cargo test
```

Covers flow-field pathing around obstacles, map connectivity for all four theaters, base placement
radius/occupancy rules, faction range bonus, economy spending, queue compute accounting, settings
persistence, difficulty/speed application, unit-id move orders and a loopback TCP LAN lockstep test.

## Development shortcuts

- `RTS_AUTOSTART=1 cargo run` — skip the menu into a single-player match.
- `RTS_AUTOSTART=host` / `RTS_AUTOSTART=join` — start a LAN session directly.
- `RTS_MENU_PAGE=server|game|display` — open a settings page at startup.
- `RTS_NET_LOG=1` — print tick/credits/actor sync lines every 200 ticks.
