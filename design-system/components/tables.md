# Tables

Class `table` on a plain `<table>`, `table-compact` for dense lists, wrapped in
`.table-wrap` when it can be wider than the page.

- Header row sticky inside `.table-wrap`; numbers right-aligned with `.num`.
- Row selection: checkbox column `.col-check`, `aria-selected` on the row,
  a bulk bar (`.bulk`) appears with the count and actions.
- Keyboard: rows are a roving tabindex (↑ ↓ move, Enter opens, Space selects);
  the context menu (right click, Shift+F10) offers the same actions.
- Links inside cells use `.link.row-link` so the main column reads as a title.
- Empty: an `EmptyState` with the next action, never an empty table.
- Pagination: 100 rows per page with `.pager`; totals in the list meta line.
