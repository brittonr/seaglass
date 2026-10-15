# Transformation Migration Strategy

## Overview

This document outlines the strategy for migrating existing transformations from the legacy system to the new transformation registry system.

## Historical Snapshot (January 2025)

This records the original migration milestone, not today's catalog or test
status. For current transformation support, see [Transformations](transformations.md)
or run `seaglass-cli list-transformations`.

- **Migration milestone**: The initial registry migration was completed.
- **Legacy execution**: The old path was marked for removal at that time.

## Migration Phases

### Phase 1: Foundation (✅ COMPLETED)
- Registry infrastructure
- Hybrid execution system
- Proof of concept transformations

### Phase 2: High-Priority Transformations (✅ COMPLETED)
Successfully migrated all high-priority transformations:

1. **String Operations** (src/transformations/string_ops.rs) ✅ COMPLETED
   - Replace ✅
   - Capitalize ✅
   - Trim ✅
   - UpperCase ✅
   - LowerCase ✅
   - Substring ✅
   - Concatenate ✅
   - Length ✅
   - Split ✅
   - Contains ✅
   - StartsWith ✅
   - EndsWith ✅
   - RemoveNonAlphanumeric ✅
   - NormalizeWhitespace ✅
   - PadLeft / PadRight ✅ (added to the shared native/WASM registry later)

2. **Numeric Operations** (src/transformations/numeric_ops.rs) ✅ COMPLETED
   - Round ✅
   - Abs ✅
   - Floor ✅
   - Ceil ✅
   - Add ✅
   - Subtract ✅
   - Multiply ✅
   - Divide ✅
   - Power ✅
   - Sqrt ✅
   - Log ✅
   - Mod ✅

3. **Data Operations** (src/transformations/data_ops.rs) ✅ COMPLETED
   - Filter ✅
   - Sort ✅
   - Deduplicate ✅

### Phase 3: Complex Transformations (✅ COMPLETED)
1. **Date/Time Operations** ✅ COMPLETED
   - ParseDate ✅
   - FormatDate ✅
   - ExtractYear ✅
   - ExtractMonth ✅
   - ExtractDay ✅
   - ExtractHour ✅
   - ExtractMinute ✅
   - ExtractWeekday ✅
   - ExtractQuarter ✅
   - AddDays ✅
   - SubtractDays ✅
   - DateDiff ✅
   - ToDate ✅

2. **Conditional Operations** ✅ COMPLETED
   - ConditionalReplace ✅
   - ConditionalTransform ✅
   - ConditionalCast ✅
   - ConditionalNull ✅

3. **Regex Operations** ✅ COMPLETED
   - RegexExtract ✅
   - RegexValidate ✅
   - RegexReplace ✅

### Phase 4: Cleanup (READY TO START)
1. Remove legacy execute_transformation_expr_legacy ⏳
2. Remove old transformation matching code ⏳
3. Remove legacy modules (string_ops.rs, numeric_ops.rs, etc.) ⏳
4. Update documentation ⏳

## Migration Template

For each transformation:

```rust
// 1. Create the struct
pub struct MyTransformation;

// 2. Implement TransformationRegistry
impl TransformationRegistry for MyTransformation {
    fn metadata(&self) -> TransformationMetadata {
        TransformationMetadata {
            name: "MyTransform".to_string(),
            category: TransformationCategory::String,
            description: "Description here".to_string(),
            parameters: vec![
                // Define parameters
            ],
            output_modes: vec![OutputMode::Replace],
            examples: vec![
                // Add examples
            ],
            validation_rules: vec![],
        }
    }

    fn execute(&self, args: &TransformationArgs) -> Result<Expr, SchemaError> {
        // Copy logic from legacy implementation
        // Update to use args.params instead of direct parameters
    }

    fn validate_params(&self, params: &HashMap<String, String>) -> Result<(), ValidationError> {
        // Add parameter validation
    }
}

// 3. Register in init_transformations()
register_transformation("MyTransform", Box::new(MyTransformation));
```

## Testing Strategy

1. **Unit Tests**: Create registry-specific tests for each migrated transformation
2. **Integration Tests**: Ensure pipelines work with both legacy and registry transformations
3. **Regression Tests**: Run all existing tests after each migration batch

## Rollout Plan

1. **Development Branch**: Migrate transformations in batches on a feature branch
2. **Testing**: Comprehensive testing of each batch
3. **Gradual Deployment**: Deploy with hybrid system, monitor for issues
4. **Full Migration**: Once stable, remove legacy system

## Benefits of Migration

1. **Simplified Addition**: New transformations require only implementing a trait
2. **Self-Documentation**: Metadata provides automatic documentation
3. **UI Generation**: Automatic form generation from metadata
4. **Better Testing**: Standardized testing patterns
5. **Type Safety**: Strong typing for parameters

## Risk Mitigation

1. **Hybrid System**: Both systems work together during migration
2. **No Breaking Changes**: Existing pipelines continue to work
3. **Incremental Migration**: Small batches reduce risk
4. **Comprehensive Testing**: Each migration is thoroughly tested
5. **Rollback Plan**: Can revert to legacy system if needed

## Success Metrics

- All transformations migrated to registry system
- No performance degradation
- Improved developer experience (measured by time to add new transformations)
- Automatic UI generation working for all transformations
- Complete test coverage maintained

## Timeline Estimate

- Phase 2: 2-3 weeks (high-priority transformations)
- Phase 3: 2-3 weeks (complex transformations)
- Phase 4: 1 week (cleanup and optimization)
- Total: 5-7 weeks for complete migration

## Next Steps

1. Create tracking issue for migration progress
2. Set up feature branch for migration work
3. Begin with string operations (most commonly used)
4. Update documentation as transformations are migrated