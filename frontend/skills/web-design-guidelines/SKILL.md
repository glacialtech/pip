---
name: web-design-guidelines
description: Practical UX and accessibility audits of focus, forms, navigation, content, responsive layout and performance.
---
# Web design guidelines for Pip

Adapted workflow inspired by Vercel's Web Interface Guidelines. Source: https://github.com/vercel-labs/agent-skills/tree/main/skills/web-design-guidelines ; current checklist: https://github.com/vercel-labs/web-interface-guidelines . This independently written checklist works offline; use web_fetch on the official source if a current standard or exact rule is requested. Never claim formal compliance from a screenshot alone.

Inspect the requested UI and source first. Audit the primary user journey before small cosmetic issues:
- Navigation: clear current location, predictable back behavior, readable labels, one obvious primary action, preserved state and recovery from errors.
- Accessibility: native controls, meaningful accessible names, labels separate from placeholders, visible keyboard focus, logical tab order, focus return after dialogs, no focus trapped behind overlays, status announcements, text alternatives and non-color indicators.
- Forms: sensible input types/autofill, paste support, field-specific validation, errors next to the problem, clear saving/success/failure states and protection against losing work.
- Layout: readable line length, consistent spacing, long-content wrapping, zoom/reflow, touch-friendly controls, safe areas, no clipped controls or unintended horizontal scrolling.
- Motion/performance: interruptible transitions, reduced-motion support, reserved image space, bounded lists, minimal layout measurements and no idle animation loops without a purpose.

Prioritize blockers, then major usability problems, then polish. For each finding give the actual file/line or visible control, reproduction, user impact and concrete fix. Distinguish inspected code, observed behavior and unverified assumptions. Recheck the affected journey after editing, including keyboard, errors and narrow layouts. Respect the user's brand and scope.
