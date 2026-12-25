# Shadows and elevation

| Token | Use |
|---|---|
| `--shadow-sm` | Rare: a raised control on a busy surface |
| `--shadow-md` | Menus, toasts, chart tooltips, the "moving in" label |
| `--shadow-lg` | Dialogs, the palette, drawers, the update notice |

Cards and panels have **no shadow**: a border separates them. Only things that
float above the page get one. Layering order is fixed by the `--z-*` tokens:
sticky 10 → dropdown 30 → overlay 40 → popover 50 → modal 60 → toast 70 →
tooltip 80.
