# AI Commander & Multi-Seat Architecture

Status: Architecture proposal  
Date: 2026-12-29

## Goal

Allow any match seat to be controlled by a human, deterministic local AI, or a cloud LLM. A match may contain several AI commanders, and each cloud-controlled seat may use a different provider/model (for example, Qwen for one seat and DeepSeek for another).

## Non-negotiable boundary

The LLM is a strategic decision service, not a game engine. It cannot mutate the world. It receives a seat-scoped observation and returns a small structured plan/action batch. The game validates every action and converts it into the same Cmd stream used by human and local-AI players.

## Proposed components

- SeatRegistry: stable SeatId, faction, team, color, spawn and controller assignment.
- Controller: Human, LocalAI, CloudAI.
- AiObservationBuilder: fog-filtered, seat-scoped snapshot; no hidden enemy positions or opponent private data.
- AiPlanner: provider-independent request/response contract.
- ProviderAdapter: endpoint/model/auth implementation for each provider.
- CredentialStore: OS secure storage, returning opaque credential handles.
- AiCommandValidator: ownership, visibility, economy, build footprint, prerequisites, target, rate and command-count checks.
- AiScheduler: minimum think interval, request cancellation, timeout and retry budget.
- HostCommandAuthority: assigns future simulation tick, canonical order and broadcasts accepted commands.
- LocalFallback: deterministic existing AI controller when cloud service is unavailable.

## Structured action vocabulary

Use a versioned JSON schema with a bounded list of high-level intents:
- Build an owned building at a legal location.
- Queue an owned unit/building production item.
- Move, attack-move or hold owned units at a legal location.
- Attack a currently visible enemy target.
- Use an available recon/EMP ability at a legal target location.
- Expand, defend or reinforce through normal player commands.

Never allow arbitrary code, shell commands, filesystem access, arbitrary entity IDs or direct simulation writes.

## LAN determinism

Only the host (or future elected authority) runs cloud inference for a cloud-AI seat. The resulting validated command batch is assigned an execution tick and broadcast. Every peer applies the identical batch in canonical order. Model response timing never directly advances simulation time. Replays store accepted commands and provider/model metadata, not credentials or full private prompts.

## API key security

- Secure OS keychain/credential vault only; no plaintext key in settings files.
- Never send keys to peers, replay files, logs, crash reports or analytics.
- Mask input; support test/delete/rotate; allow cloud AI to be disabled globally.
- Disclose before sending match observations to an external provider.
- Treat provider output as untrusted; enforce response size, schema, timeout, request rate and cost budget.

## Delivery sequence

1. Finalize UI flows and seat configuration model.
2. Generalize fixed two-player assumptions and add local multi-AI skirmish configuration.
3. Implement provider-neutral mock adapter and strict command validation.
4. Implement credential vault and provider adapters.
5. Add host-authoritative LAN command scheduling and reconnect/fallback tests.
6. Add mocked provider integration tests; real API tests are opt-in and never require committed keys.
