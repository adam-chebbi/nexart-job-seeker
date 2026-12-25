# Form pages

Examples: Settings → My profile, Email, AI providers; Onboarding steps;
template editor; sending settings.

```
Section heading
[Field label]          [Field label]
[input              ]  [input              ]
Hint under the field, error replaces the hint
…
Sticky action bar: [Save my profile]  Unsaved changes
```

- `FormGrid` two columns, one under 760 px container width; `wide` spans both.
- Lists of short values use `TagInput` (Enter/comma adds, Backspace removes).
- Choices with explanation use `.choice` cards (radio semantics).
- Autosave only where loss is cheap (notes, sending settings on blur); explicit
  Save elsewhere, with an "Unsaved changes" hint.
