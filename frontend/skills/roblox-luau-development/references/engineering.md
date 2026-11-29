# Luau and Roblox engineering

## Types and module boundaries

Choose the script context and module responsibilities before sharing state. Use gradual typing and strict checking where suitable; narrow optional values before accessing properties. Define input/output types at module boundaries rather than spreading unchecked casts through callers. A type cast is not runtime validation of a network payload. Diagnose a minimal example with Script Analysis or an available Luau checker, and distinguish static checks from execution tests.

## Events, asynchronous work and lifetime

Separate one-time setup from recurring events. Handle character respawns, UI replacement, streaming and instance destruction explicitly. Keep references to owned connections/tasks and release them when a feature unloads. Use bounded waits and a cancellation/timeout path where readiness is uncertain. Do not assume an instance path copied from one screenshot exists in the selected project. Avoid polling when a relevant event can deliver the change.

## Client/server communication

Remote events are asynchronous messages; remote functions include a yielding response path. Choose based on whether a result is needed and handle a receiver's failure or delay. Define payload contracts and validate values, ownership and allowed state transitions at the server. Compute authoritative outcomes from server-side evidence rather than trusting a client-supplied result. Keep these checks separate from cosmetic client UI updates.

## UI and gameplay state

Drive interface state from an explicit model. Keep buttons responsive during requests; show pending, confirmed and failed outcomes and prevent accidental duplicate submissions. Distinguish input handling, rendering and state mutation. Test changing selection, respawn, disconnect and reload. Do not claim persistence merely because a label or local property changed.

## Testing and performance

Use a local Studio client/server session to verify the actual boundary, including malformed inputs and delayed responses when relevant. Profile before optimizing; do not add permanent per-frame work for an infrequent event. Cache only objects whose lifetime is understood and invalidate them when their scope changes. Report separately whether source was inspected, static checking passed and behavior was tested in Studio.

## Sources

- https://create.roblox.com/docs/luau/type-checking
- https://create.roblox.com/docs/scripting/events/remote
- https://create.roblox.com/docs/projects/client-server
- https://luau.org/sandbox/

Use current documentation matching the selected project. Executor-specific globals remain separate host extensions, not automatically official Roblox APIs.
