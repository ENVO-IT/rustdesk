---
trigger: always_on
---

# Alpine Remote client: Command Center v1.7 in Flutter

The design rules in `70-command-center-design-rules.md` are written for Next.js/Tailwind. In this
Flutter client they apply through the theme in `flutter/lib/common.dart` (`MyTheme`), which maps
the Command Center tokens. Use those values; never add new ad-hoc colours.

| Token | Light | Dark |
|---|---|---|
| workspace (page) | `#EDF1F0` | `#0D1110` |
| card | `#FFFFFF` | `#1A2420` |
| muted | `#F3F6F5` | `#24312A` |
| border-strong / border | `#C3D0C9` / `#E0E7E3` | `#506258` / `#34483D` |
| foreground / muted-foreground | `#24372F` / `#586C62` | `#FAFAFA` / `#B2B2B2` |
| primary / primary-foreground | `#365E49` / `#FFFFFF` | `#93C8A6` / `#121715` |

- Font: Inter (assets cut in CI). Buttons: 8 px corners, at least 44 px tall for primary actions.
- Logo: `rgb(159, 203, 174)` is never changed; on dark surfaces it is only brightened (×1.3).
- User-facing Alpine texts go through `translate()` with Danish and English entries.
