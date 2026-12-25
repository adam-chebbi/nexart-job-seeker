# Component guidelines

1. Reach for the kit first (`PageHead`, `Tabs`, `Field`, `FormGrid`, `Alert`,
   `Pill`, `Stat`, `Modal`, `Menu`, `EmptyState`, `Skeleton`, `toast`,
   `confirmAction`). Add to the kit only when two screens need the same thing.
2. Every interactive element is a real `button`, `a`, `input` or `select`
   with a visible label or `aria-label`.
3. States to design for each component: default, hover, focus-visible,
   active, disabled, loading (`.is-loading`), empty, error, selected.
4. Text: English inside `t("…")`, sentence case, plain words, say what will
   happen ("Approve 12 applications?"), never blame the user.
5. Destructive or outward actions go through `confirmAction` with the exact facts.
6. Lists with codes from Rust use `labels.ts` so translations stay testable.
