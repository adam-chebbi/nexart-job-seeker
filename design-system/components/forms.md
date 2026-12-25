# Forms

| Part | Code |
|---|---|
| Field with label, hint, error | `<Field label hint error wide>` or `<label className="field"><span>Label</span><input/></label>` |
| Two-column grid | `<FormGrid>` / `.form-grid`; `wide` or `.span2` spans both columns; one column in narrow content |
| Actions under a form | `.form-actions` |
| Checkbox with text | `<label className="check">` |
| On/off setting | `.switch` |
| Card choice | `.choice` (row) or `.choice.choice-stack` (stacked), `aria-pressed` when it is a selection |

Inputs, selects and textareas are styled globally in
[`base.css`](../../src/design/base.css): 36px high, sunken background, strong
border on hover, focus border plus ring, `aria-invalid="true"` turns the border
red. `.compact` makes a 28px control for tables and toolbars.

## Rules

- Every control has a visible label. Field labels are small caps above the control.
- Validate on save, not on each key. Show the error under the field
  (`field-error`, `role="alert"`) and keep what the person typed.
- Required fields are few; mark them with `.field-required` only when a form
  mixes required and optional fields.
- Secrets use `type="password"`, `autoComplete="off"`, and a Paste button.
- Unknown facts stay in `[brackets]` in drafts; forms never invent defaults
  for legal mentions.
