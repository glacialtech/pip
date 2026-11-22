---
name: ui-ux-pro-max
description: Product-aware UI/UX decisions for layouts, colors, typography, forms, navigation and responsive interfaces.
---
# UI/UX Pro Max for Pip

Knowledge edition of NextLevelBuilder's UI/UX Pro Max: https://github.com/nextlevelbuilder/ui-ux-pro-max-skill . Read `references/quick-reference.md` for the detailed UX rules, paging with nextOffset. Read `references/pro-rules.md` for app polish. `references/upstream.md` preserves the upstream workflow and `references/LICENSE.md` its MIT license.

This edition bundles Markdown guidance, not the Python search engine, CSV datasets, font catalog or GSAP presets. Do not run the upstream search commands or claim a database match unless that engine has separately been found and tested. Use the bundled rules directly and label recommendations as design judgment.

Identify the product, audience, primary task, existing design language and actual implementation stack. For a new design, choose a coherent layout, palette, typography and density before coding. For a targeted bug, fix that journey without redesigning the whole app.

Prioritize: accessibility and operable controls; feedback and recovery; performance and stable layout; product/style fit; responsive layout; type and color; meaningful motion; forms; navigation; then chart polish. Use semantic tokens, clear hierarchy, useful content and predictable actions. Consider empty, loading, disabled, success, error and overflow states, dark/light themes and reduced motion. Validate contrast using measurements when possible rather than guessing from a screenshot.

Match the user's style and hardware budget. For Pip, avoid adding always-running effects, large font packages or an animation framework for simple transitions. Review the rendered result and the complete user journey, not just isolated cards. Explain concrete improvements and any checks that remain unverified.
