# Iron Frontier — Product, Camera & UI/UX Specification

Status: Design baseline v1.0  
Date: 2026-12-29  
Branch: feature/realistic-3d-vertical-slice

## 1. Product identity

Iron Frontier is an original modern/near-future military real-time strategy game. It may use familiar RTS genre conventions, but must have its own factions, equipment silhouettes, map compositions, terminology, audio identity, interface hierarchy, animation language and visual design.

The target is a polished 3D RTS with a classic high-angle battlefield presentation, solo skirmishes against multiple AI commanders, and private LAN matches. A player can mix human and AI-controlled seats, form teams, and optionally assign different cloud model providers to different AI seats.

## 2. Camera and dimensional presentation

### Reference category, not asset reference

Classic early Red Alert games use a 2D isometric / oblique tile-based presentation: the battlefield is drawn from a fixed elevated diagonal viewpoint using 2D terrain and unit imagery. It is not a modern fully navigable 3D camera scene. The familiar classic presentation is best described as 2D isometric.

### Our implementation target

Use a real 3D scene presented through an isometric-style orthographic camera (informally a 2.5D presentation, while world geometry remains 3D).

- Default: elevated oblique camera, orthographic projection, stable battlefield framing.
- Controls: pan, zoom, rotate in 90-degree steps; optional limited free orbit in settings.
- Keep default pitch fixed so movement, selection, range and building placement remain predictable.
- Ensure tall buildings/trees do not hide critical units; use fade/outline/occlusion rules where necessary.
- Align world grid/build footprints with the camera's projected diamond-like visual rhythm without copying another game's tile art or map layout.
- Support mouse, keyboard, touch and external mobile keyboard/mouse.
- Camera presets: Strategic (default), Close Tactical, and Accessibility (higher pitch / reduced motion).

## 3. Visual direction

Target: high-quality grounded realism with a restrained near-future military identity.

- Models: coherent real-world scale, plausible mechanical construction, distinct silhouettes per role, modular detail levels (LOD), original geometry and materials.
- Materials: PBR metal/paint/rubber/glass/concrete/soil/foliage; avoid excessive emissive neon and toy-like proportions.
- Terrain: authored height variation, readable roads, rivers, bridges, ridgelines, cover, vegetation clusters, industrial ruins and strategic resource sites.
- Lighting: consistent sun/sky, contact shadows, ambient occlusion where performant, controlled atmospheric haze.
- Factions: original visual grammar and color accents, not real national insignia or protected military/game logos.
- Effects: readable projectile trails, muzzle flashes, impact dust, smoke, fire, radar/EMP effects and construction animations.
- Performance: quality tiers, instancing/batching, LOD, culling and mobile-friendly material variants.
- Every external asset must have a recorded source and compatible license. Unclear provenance means do not ship it.

## 4. Screen information architecture

### 4.1 Main menu

Primary navigation: Continue / Quick Skirmish; Single-player Skirmish; LAN Multiplayer; Campaign / Operations (future, disabled until content exists); Settings; Credits / Legal.

Use a live but non-interactive 3D battlefield background with subtle camera motion. Main actions remain immediately visible.

### 4.2 Skirmish setup

One setup workspace with three areas:

A. Map and match:
- Map browser with large preview, map name, size, biome, strategic features, supported seat count and spawn layout.
- Match rules: mode, victory condition, starting resources, game speed, fog rules, seed and optional time limit.
- Preview shows all spawn points, resource sites and team relationships.

B. Player seats:
- Add/remove seats up to the tested match limit.
- Each seat has controller (Human / Local AI / Cloud AI), faction, team, color, spawn point and optional handicap.
- Allow reorder; validate spawn collisions and team balance.
- LAN participants occupy seats through lobby assignment.

C. AI commander:
- Local AI: difficulty, strategic style and aggression.
- Cloud AI: provider, model, saved credential reference, behavior profile, response budget and fallback policy.
- Show provider connection status without exposing the secret.
- Each AI seat can use a different provider/model, including Qwen, DeepSeek and other compatible services.
- Provide Test Connection and a clear Cloud AI unavailable → Local AI fallback.
- A cloud key is never required to play.

### 4.3 AI provider settings

- Provider catalog with generic compatible endpoint support where permitted.
- Provider name, endpoint URL, model ID, credential entry, connection test, latency and last error.
- Store credentials through OS secure storage; settings store only an opaque credential handle.
- Explicitly disclose before sending match observations to a third-party model.
- Per-provider timeout, token/response budget and optional spending cap.
- Delete/rotate credentials; disable cloud inference globally.
- No secrets in telemetry, logs, save games, replay files, LAN messages or crash dumps.

### 4.4 LAN lobby

- Room list / direct IP join, host status, network quality, map preview and match settings.
- Seat assignment and team/faction selection controlled by host.
- Cloud AI execution is host-authoritative; clients see provider/model display names and seat status, never credentials.
- Ready state, start validation, disconnect/reconnect status and simulation version compatibility.

### 4.5 In-match battlefield HUD

- Top bar: energy, compute, power generation/load, income, population/supply, match clock and alerts.
- Left production rail: construction categories and production queues; show costs, prerequisites, disabled reasons and queue progress.
- Bottom command deck: context-sensitive commands, attack-move, stop, hold, deploy, abilities and formation controls.
- Right strategic panel: minimap, objectives, team status, event feed and optional AI commander activity summary.
- Selection inspector: selected unit/building, health, armor/role, range, status effects and available commands.
- World feedback: placement ghost, valid/invalid footprint, selection brackets, command pings, path preview, attack range and fog state.
- AI status: Planning / Executing / Waiting / Fallback and last action summary, not a noisy chat window by default.
- Desktop and mobile layouts must be intentionally designed separately; mobile uses collapsible panels and a touch-first command deck.

### 4.6 Pause and results

Pause: resume, controls, graphics/audio, surrender, leave match.  
Results: winner/team, seat roster, economy/combat summary, objective timeline, replay/save.  
Replays store deterministic commands and model metadata, never API keys or private prompts.

## 5. AI commander behavior

Supported combinations:
- Human vs multiple AI opponents.
- Human + AI allies vs AI team.
- Multiple human players with AI allies/opponents.
- Multiple AI seats on different teams.
- Different provider/model per cloud AI seat.

Safe command pipeline:
1. Build a compact observation from that seat's legal visible state only.
2. Send it asynchronously with a strict command schema.
3. Parse structured output; reject malformed or free-form commands.
4. Validate ownership, visibility, resources, prerequisites, placement, target legality, cooldowns and rate limits.
5. Convert accepted actions to the same deterministic Cmd types used by humans/local AI.
6. Host assigns an execution tick and broadcasts the validated command to LAN peers.
7. Peers apply the same ordered command stream; periodic hashes detect divergence.

The model never receives unrestricted simulation memory and never writes directly to the world.

Resilience:
- Local deterministic AI remains available as offline/default fallback.
- Per-seat request interval, timeout, retry cap, token cap and optional budget cap.
- Use event-driven decisions; do not call a model every simulation tick.
- Provider failure, internet loss, quota exhaustion or invalid credentials switches to local AI with a clear notice.
- Never expose one player's API key to other LAN clients.

## 6. Technical architecture decisions

- Preserve the pure deterministic simulation boundary: all controllers emit validated Cmd values.
- Generalize fixed two-player assumptions into a seat/team model before claiming more-than-two participant support.
- Separate SeatId, TeamId, FactionId, ControllerKind and network peer identity.
- Use provider adapters; do not hardwire gameplay to one vendor.
- Provider calls stay outside deterministic simulation and never block the render frame.
- Host-authoritative AI command scheduling is mandatory for LAN lockstep.
- Model responses are untrusted input: schema validation, bounds checks, ownership checks, rate limits and fallback are mandatory.
- Store secrets in platform secure storage and obtain explicit consent before sending observations externally.

## 7. Copyright and clean-room rules

Permitted: general RTS genre conventions, independently designed isometric camera behavior, original modern military fiction, original UI layouts, original models and licensed generic assets.

Forbidden: copied/extracted game files, ripped textures/models/audio, recreated logos/units/factions/story, traced screenshots, near-identical signature UI layouts, proprietary engine code, or prompts asking a model to imitate a named game's exact art/assets.

Maintain an asset license register before importing third-party assets: creator, source, license/version, attribution, modifications and redistribution rights.

## 8. Acceptance checklist

- [ ] Isometric 3D camera works with mouse, keyboard and touch.
- [ ] Main menu, map browser, skirmish setup, seat editor, AI settings, LAN lobby, battlefield HUD, pause and results are consistent.
- [ ] Multiple human and AI seats can be configured and assigned to teams.
- [ ] Each cloud AI seat can use a different provider/model.
- [ ] API keys are securely stored and never transmitted to peers or written to logs/replays.
- [ ] AI sees only legal fog-of-war observations and issues validated player commands.
- [ ] Host-authoritative AI commands keep LAN lockstep deterministic.
- [ ] Provider failure, internet loss and quota exhaustion trigger local-AI fallback.
- [ ] All shipped assets have compatible licenses and documented provenance.
- [ ] Full platform CI and real runtime/device visual tests pass.
- [ ] No merge to main, PR, tag or release without explicit owner approval.
