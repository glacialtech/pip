---
name: design-system-patterns
description: Consistent spacing, semantic tokens, themes, component variants and reusable interface foundations.
---
# Design systems for Pip

Read `references/upstream.md` and, when needed, `references/details.md` for wshobson/agents' design-system patterns. MIT attribution is in `references/LICENSE.md`.

Audit existing components and tokens before introducing new ones. Separate primitive values (palette/spacing), semantic roles (surface/text/action/status) and component-specific variants. Prefer existing CSS custom properties and the current stack; examples do not authorize installing token compilers or a component library.

Define a restrained spacing/type/radius/elevation scale. Use layout gaps and shared padding rather than one-off margin patches. Document component sizes, variants and interactive states. Align controls and labels by shared geometry; verify compact and expanded layouts, long labels, validation messages and scroll boundaries.

Use semantic color names and consistent focus/disabled/error states. Verify contrast in every supported theme, including native selects and scrollbars. Respect system preferences, reduced motion and high-contrast requirements. Preserve existing brand decisions and page-specific overrides rather than generating a conflicting system.

Change shared tokens deliberately: inspect all affected consumers and provide migration notes when an API changes. Check representative pages and states after the change. Keep components accessible and simple enough to work without runtime measurement or new always-on services.
