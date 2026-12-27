# Iron Frontier: Unmanned Era

Original modern-warfare RTS built with Rust + Bevy 0.20 (single-player vs AI, cross-platform).
All factions, buildings, weapons, maps, art and sound effects are original; nothing is copied from
Red Alert or any other commercial RTS.

## Run

```bash
cargo run
```

Desktop entry is just `rts_game::run()`; the same library exposes the mobile entry point.

## Gameplay

1. Pick one of **four 72×40 theaters** and one of **two asymmetric factions** on the main menu.
2. You start with a **Base Vehicle (MCV)** in the west. Select it and press **D** (or click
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
- Menu: click map and faction cards, then `DEPLOY TO BATTLE`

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
│   ├── ui.rs             main menu, HUD, input, camera, overlays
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
radius/occupancy rules, faction range bonus, economy spending and queue compute accounting.
