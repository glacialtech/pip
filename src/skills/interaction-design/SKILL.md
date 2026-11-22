---
name: interaction-design
description: Smooth, interruptible transitions, microinteractions, loading feedback and accessible motion without wasted CPU.
---
# Interaction design for Pip

Read `references/upstream.md` for wshobson/agents' complete interaction-design patterns. MIT attribution is in `references/LICENSE.md`. Examples using a framework do not require adding that framework.

Map the states and transitions before choosing animation: idle, hover, focus, pressed, loading, success, error, expanded and collapsed. Every interaction should acknowledge input promptly, preserve context and let the user recover. Reserve loading space and show useful progress rather than an endless decorative animation.

Use a small consistent timing scale: brief feedback, slightly longer panel changes. Prefer transform/opacity and stable geometry. Avoid transition:all, repeated DOM measurement, competing CSS/JS animations, independent timers for the same transition and unbounded event listeners. Native window resizing and DOM animations must share a single state owner; inspect transition reversal and rapid repeated input for jitter.

Support reduced motion, keyboard operation, focus management and alternatives to drag/hover-only controls. Let new input interrupt a transition and settle from the current state. Cancel timers/listeners when a view closes. Keep idle CPU quiet and avoid permanent will-change layers.

Verify open/close/reverse, repeated clicks, slow responses, failures and reduced motion. Do not call an animation smooth based only on its source: observe it if the environment permits, and state what was tested.
