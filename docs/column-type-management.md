# Column Type Management

Seaglass shows each table column with a stable, user-facing type label and lets you add a conversion from the column header menu before using the column in later transformations.

## Open the conversion menu

1. Load data in the visual editor.
2. Find the type badge in the column header, such as `Text`, `Integer`, `Decimal`, `Date`, `DateTime`, or `Boolean`.
3. Click the badge to open the conversion menu.
4. Choose a target type after the preview reports that the full loaded column can be converted.

The conversion is applied as one undoable action. One Undo removes both the conversion transformation and the refreshed output; one Redo reapplies both.

## Supported labels and conversions

| UI label | Common source dtype | Conversion target |
| --- | --- | --- |
| `Text` | string/text columns | `ToString` |
| `Integer` | signed/unsigned integer columns | `ToInt` |
| `Decimal` | floating-point columns | `ToFloat` |
| `Date` | date-only columns | `ToDate` |
| `DateTime` | timestamp columns | `ToDateTime` |
| `Boolean` | true/false columns | `ToBoolean` |
| `Time` | time-of-day columns | display only |
| `Duration` | elapsed-time columns | display only |
| `Binary` | binary/blob columns | display only |
| `List` | nested list columns | display only |
| `Null` | all-null columns | display only |
| `Unknown` | other Polars dtypes | no comprehensive UX claim yet |

Current display coverage includes common scalar types plus time, duration, binary, list, and null columns. Polars categorical, array, struct, and decimal precision/scale dtypes may still display as `Unknown` or lack specialized conversion UX.

## Preview before apply

The menu validates available values from the full loaded column, not just the visible page. Empty and null-like values are ignored for preview validation.

Valid previews show how many full-column values can be converted. Invalid previews disable the target option and list a few row-numbered examples, such as `row 2: not-a-date`. Fix the source data or choose a different target before applying.

If a later transformation still fails with a type mismatch, Seaglass appends guidance to use this column header type menu and convert the input first.

## Date and DateTime formats

Date and DateTime targets include an optional parse-format input.

- Leave the format blank to use backend/default inference.
- Enter a format to preview and apply with that exact parser.
- Common examples:
  - Date: `%Y-%m-%d`
  - DateTime: `%Y-%m-%d %H:%M:%S`
  - RFC3339-style strings are accepted by the DateTime preview path.

A non-empty format is attached to the conversion transformation. A blank format keeps the transformation format parameter absent.

## Examples

### Convert numeric text to Integer

Input column values:

```text
"10"
"25"
"42"
```

Open the `Text` badge menu, choose `Integer`, confirm the preview is valid, and apply. Later numeric transformations can then operate on the converted column.

### Convert formatted text to Date

Input column values:

```text
"2026-05-11"
"2026-05-12"
```

Open the `Text` badge menu, choose `Date`, leave the format blank or enter `%Y-%m-%d`, confirm the full-column preview, and apply.

### Handle invalid values

Input column values:

```text
"2026-05-11"
"not-a-date"
```

The `Date` preview reports the invalid row and disables the conversion. Correct or filter the invalid value before applying the conversion.

## Verification coverage

Column type behavior is covered by focused unit, web, parity, and live browser checks. The implementation plan and command list live in [COLUMN_TYPE_MANAGEMENT_PLAN.md](COLUMN_TYPE_MANAGEMENT_PLAN.md).
