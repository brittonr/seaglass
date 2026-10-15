# Displaying Aggregation-Based Validations in Seaglass

## Current Display System Challenges

The current validation display system is designed for **row-level validations**:
- Each `ValidationErrorRecord` maps to a specific row and column
- Cell highlighting requires exact row/column coordinates
- Tooltips show the specific value that failed

## Challenges with Aggregation Validations

### 1. **No Single Row to Highlight**
When `SUM(DebitAmount) GROUP BY CompanyCode != SUM(CreditAmount) GROUP BY CompanyCode`:
- The error applies to ALL rows with that CompanyCode
- No single cell contains the "wrong" value
- The issue is the aggregate, not individual values

### 2. **Multiple Display Strategies Needed**

#### Strategy A: Highlight All Affected Rows
```rust
// For company "1030" with balance mismatch
// Highlight ALL rows where CompanyCode = "1030"
```
**Pros**: Users see all contributing rows
**Cons**: May highlight hundreds of rows, overwhelming the display

#### Strategy B: Summary-Only Display
```rust
// Show in validation summary panel only
// "Company 1030: Debits ($150,000) != Credits ($148,500)"
```
**Pros**: Clean, clear message
**Cons**: No visual connection to the data table

#### Strategy C: Virtual Aggregate Row
```rust
// Add a virtual summary row to the display
// [CompanyCode: 1030, DebitTotal: 150000, CreditTotal: 148500, Difference: 1500]
```
**Pros**: Shows the actual aggregated values
**Cons**: Mixing detail and summary data can confuse users

#### Strategy D: Group Header Highlighting
```rust
// When grouped by CompanyCode, highlight the group header
// ▼ Company 1030 (20 rows) ⚠️ Balance mismatch: $1,500
```
**Pros**: Clear association with the group
**Cons**: Requires grouping UI feature

## Proposed Solution: Hybrid Display System

### 1. **Extended ValidationErrorRecord**
```rust
pub enum ValidationErrorRecord {
    // Existing row-level validation
    RowLevel {
        row: usize,
        column: String,
        value: String,
        // ... other fields
    },
    
    // New aggregate-level validation
    AggregateLevel {
        group_by_values: HashMap<String, String>, // e.g., {"CompanyCode": "1030"}
        affected_rows: Vec<usize>,                // All rows in this group
        aggregate_values: HashMap<String, Value>, // e.g., {"DebitSum": 150000, "CreditSum": 148500}
        message: String,
        severity: Severity,
        color: String,
    },
}
```

### 2. **Multi-Level Display Components**

#### A. **Data Table Enhancement**
```rust
// Option 1: Subtle highlighting of all affected rows
// Light background tint + group indicator in first column
fn render_table_with_aggregate_validation(validation: &AggregateValidation) {
    // Add a small badge/icon in the first column for affected rows
    // Lighter background color (10% opacity instead of 30%)
    // Tooltip shows group-level error message
}

// Option 2: Collapsible group sections
fn render_grouped_table() {
    // Group rows by validation grouping columns
    // Show validation status in group header
    // Expand/collapse to see individual rows
}
```

#### B. **Validation Summary Panel**
```rsx
fn AggregateValidationSummary(props: AggregateValidationProps) -> Element {
    rsx! {
        div { class: "aggregate-validation-summary",
            h3 { "Balance Validations" }
            
            for validation in props.aggregate_validations {
                div { class: "validation-group",
                    div { class: "group-header",
                        span { class: "group-key",
                            "{validation.group_description()}" // e.g., "Company 1030"
                        }
                        span { class: "validation-status {validation.severity}",
                            "{validation.icon()} {validation.short_message()}"
                        }
                    }
                    
                    details { class: "validation-details",
                        summary { "Details ({validation.affected_rows.len()} rows affected)" }
                        
                        div { class: "aggregate-values",
                            for (key, value) in validation.aggregate_values {
                                div { class: "aggregate-value",
                                    span { class: "label", "{key}:" }
                                    span { class: "value", "{value}" }
                                }
                            }
                        }
                        
                        button { 
                            onclick: move |_| highlight_affected_rows(validation.affected_rows),
                            "Show Affected Rows"
                        }
                    }
                }
            }
        }
    }
}
```

#### C. **Interactive Features**
```rust
// Click on aggregate validation to:
// 1. Filter table to show only affected rows
// 2. Highlight the grouping column(s)
// 3. Show calculation breakdown

fn show_validation_breakdown(validation: &AggregateValidation) {
    // Open modal/sidebar showing:
    // - The validation expression
    // - Step-by-step calculation
    // - List of all contributing rows
    // - Options to export/fix the data
}
```

### 3. **Visual Design Guidelines**

#### For Row-Level Validations (Current)
- **Cell background**: 30% opacity color
- **Border**: 2px solid color
- **Icon**: In cell or row header
- **Tooltip**: Specific error message

#### For Aggregate Validations (New)
- **Row indicator**: Small badge/icon in first column
- **Row background**: 10% opacity (subtle indication)
- **Group header**: Bold with validation status icon
- **Summary card**: Prominent in validation panel
- **Interactive**: Click to filter/highlight affected rows

### 4. **Implementation Example**

```rust
// In validation execution
fn execute_aggregate_validation(
    df: &DataFrame,
    rule: &AggregateValidationRule,
) -> Result<Vec<ValidationErrorRecord>> {
    // 1. Compute aggregates
    let aggregates = df
        .lazy()
        .groupby(&rule.group_by)
        .agg(&rule.aggregations)
        .collect()?;
    
    // 2. Evaluate condition on aggregates
    let failures = evaluate_aggregate_condition(&aggregates, &rule.condition)?;
    
    // 3. For each failed group, find affected rows
    let mut errors = Vec::new();
    for failure in failures {
        let affected_rows = find_rows_in_group(df, &failure.group_values)?;
        
        errors.push(ValidationErrorRecord::AggregateLevel {
            group_by_values: failure.group_values,
            affected_rows,
            aggregate_values: failure.aggregate_values,
            message: format_aggregate_message(&rule, &failure),
            severity: rule.severity,
            color: rule.color.clone(),
        });
    }
    
    Ok(errors)
}

// In UI rendering
fn render_validation_highlights(
    table_data: &TableData,
    validations: &[ValidationErrorRecord],
) -> Element {
    let mut cell_highlights = HashMap::new();
    let mut row_badges = HashMap::new();
    let mut aggregate_summaries = Vec::new();
    
    for validation in validations {
        match validation {
            ValidationErrorRecord::RowLevel { row, column, .. } => {
                // Current behavior
                cell_highlights.insert((*row, column.clone()), validation);
            }
            ValidationErrorRecord::AggregateLevel { affected_rows, .. } => {
                // New behavior
                for row in affected_rows {
                    row_badges.entry(*row).or_insert(Vec::new()).push(validation);
                }
                aggregate_summaries.push(validation);
            }
        }
    }
    
    // Render table with both cell highlights and row badges
    // Render aggregate summary panel
}
```

### 5. **User Experience Flow**

1. **Initial View**: 
   - Summary panel shows "❌ 3 companies have balance mismatches"
   - Affected rows have subtle indicator badges

2. **Hover on Summary**:
   - Shows breakdown: "Company 1030: Debit $150k ≠ Credit $148.5k"

3. **Click on Summary**:
   - Table filters to show only Company 1030 rows
   - Grouping columns highlighted
   - Debit/Credit columns emphasized

4. **Detailed View**:
   - Modal shows calculation breakdown
   - Option to export affected rows
   - Suggestions for resolution

## Benefits of This Approach

1. **Preserves Current System**: Row-level validations work unchanged
2. **Clear Visual Hierarchy**: Aggregate issues shown at appropriate level
3. **Interactive Discovery**: Users can drill down from summary to details
4. **Scalable**: Works for 10 rows or 10,000 rows
5. **Flexible**: Supports different types of aggregate validations

## Migration Path

1. **Phase 1**: Add aggregate validation summary panel (no table changes)
2. **Phase 2**: Add row badges for affected rows
3. **Phase 3**: Implement interactive filtering/highlighting
4. **Phase 4**: Add group-by view with inline validation status

This approach maintains the clarity of Seaglass's current validation display while extending it to handle the complexity of aggregate validations.