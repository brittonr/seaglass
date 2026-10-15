# Rust Code Guidelines

This document outlines Rust-specific coding principles and patterns used in Seaglass. These guidelines implement [Tiger Style](../tigerstyle.md) principles for Rust development.

## Architectural Pattern: Functional Core, Imperative Shell

**All Rust code MUST follow the functional core, imperative shell pattern.** This is the primary architectural principle—it governs how every module, function, and service is structured.

### The Pattern

Separate pure business logic (the **functional core**) from side effects (the **imperative shell**):

| Functional Core (Pure) | Imperative Shell (Impure) |
|---|---|
| Data transformations | File I/O |
| Validation and parsing | Network operations |
| Business rules | State mutations |
| Condition evaluation | Cache read/write |
| Type conversions | Logging |
| Pipeline operations | UI rendering |

### Rules

1. **Pure functions take data in, return data out.** No `&mut`, no I/O, no logging, no global state.
2. **Shell functions orchestrate.** They call I/O, then pass results to pure functions, then write outputs.
3. **Never mix.** A function is either pure or a shell function. If it does both, split it.
4. **Push effects to the edges.** I/O happens at the start (read) and end (write) of a pipeline, with pure computation in between.

### Example

```rust
// FUNCTIONAL CORE - pure, no side effects
fn validate_columns(df: &DataFrame, required: &[&str]) -> Result<(), ValidationError> {
    let missing: Vec<_> = required.iter()
        .filter(|col| df.column(col).is_err())
        .collect();
    if missing.is_empty() { Ok(()) }
    else { Err(ValidationError::MissingColumns(missing)) }
}

fn apply_transform(df: DataFrame, config: &TransformConfig) -> Result<DataFrame> {
    // Pure data transformation - no I/O
}

// IMPERATIVE SHELL - orchestrates I/O and pure functions
fn run_pipeline(input_path: &Path, output_path: &Path) -> Result<()> {
    let df = CsvReader::from_path(input_path)?.finish()?;  // I/O
    let config = load_config()?;                             // I/O

    validate_columns(&df, &config.required_columns)?;        // Pure
    let result = apply_transform(df, &config)?;              // Pure

    CsvWriter::new(File::create(output_path)?).finish(&mut result)?;  // I/O
    Ok(())
}
```

### Testing Benefit

Pure core functions need no mocking, no test fixtures, no setup/teardown:

```rust
#[test]
fn test_validate_columns_missing() {
    let df = df!("name" => &["a"], "age" => &[1]).unwrap();
    let result = validate_columns(&df, &["name", "email"]);
    assert!(result.is_err());
}
```

Shell functions get integration tests that verify I/O wiring works end-to-end.

## Core Principles (Tiger Style Foundation)

### 1. Modular Design
- **Single Responsibility**: Each function should do ONE thing well
- **Small Functions**: Aim for functions under 20 lines
- **Clear Naming**: Function names should describe what they do, not how
- **Minimal Dependencies**: Functions should depend on the minimum necessary inputs

### 2. Composability
- **Pure Functions First**: Build the functional core with pure functions—no state, no I/O
- **Return Types Over Side Effects**: Return results instead of modifying parameters
- **Use Traits**: Define behavior through traits for maximum flexibility
- **Builder Pattern**: Use builder pattern for complex object construction

### 3. Testability
- **Pure core = trivial tests**: Pure functions are tested with simple input/output assertions
- **Dependency Injection**: Accept dependencies as parameters for shell functions
- **Mock-friendly Interfaces**: Use traits for external dependencies in the imperative shell
- **No Hidden State**: Avoid global state and implicit dependencies

## Service Layer Architecture

The codebase follows a service-oriented architecture for business logic:

### Core Services
- **Export Service** (`src/services/export_service.rs`): CSV export and data conversion
- **Transformation Factory** (`src/services/transformation_factory.rs`): Transformation creation and validation
- **DataFrame Display** (`src/services/dataframe_display.rs`): Data formatting and table extraction for UI
- **Pipeline I/O Service** (`src/services/pipeline_io_service.rs`): Pipeline serialization and file operations
- **Node Service** (`src/services/node_service.rs`): Node relationship management and dependency resolution
- **File Import Service** (`src/services/file_import_service.rs`): File format detection and data import
- **Layout Service** (`src/services/layout_service.rs`): UI layout persistence
- **State Service** (`src/services/state_service.rs`): Application state management

### Service Design Pattern
```rust
// Define service with clear error types
#[derive(Error, Debug)]
pub enum ServiceError {
    #[error("Operation failed: {0}")]
    OperationFailed(String),
    
    #[error("Invalid input: {0}")]
    InvalidInput(String),
}

// Service struct with injected dependencies
pub struct MyService {
    // Dependencies as fields
}

impl MyService {
    // Pure functions for business logic
    pub fn process_data(&self, input: &Data) -> Result<Output, ServiceError> {
        // Implementation
    }
}
```

## Rust-Specific Patterns

### Function Decomposition
```rust
// ❌ BAD: Monolithic function
fn process_user_data(data: &str) -> Result<User, Error> {
    // validation logic mixed with parsing
    // business rules mixed with data transformation
    // error handling scattered throughout
}

// ✅ GOOD: Decomposed functions
fn validate_input(data: &str) -> Result<&str, ValidationError> { }
fn parse_user_data(data: &str) -> Result<RawUser, ParseError> { }
fn apply_business_rules(raw: RawUser) -> Result<User, BusinessError> { }
fn process_user_data(data: &str) -> Result<User, Error> {
    validate_input(data)?
        .pipe(parse_user_data)?
        .pipe(apply_business_rules)
}
```

### Trait-Based Composition
```rust
// Define behavior through traits
trait Validator<T> {
    fn validate(&self, item: &T) -> Result<(), ValidationError>;
}

trait Parser<T, U> {
    fn parse(&self, input: T) -> Result<U, ParseError>;
}

// Compose behaviors
struct Pipeline<V: Validator<String>, P: Parser<String, User>> {
    validator: V,
    parser: P,
}
```

### Error Handling
```rust
// Use custom error types for each module
#[derive(Debug, thiserror::Error)]
enum ModuleError {
    #[error("Validation failed: {0}")]
    Validation(String),
    #[error("Parse error: {0}")]
    Parse(String),
}

// Compose errors at module boundaries
#[derive(Debug, thiserror::Error)]
enum AppError {
    #[error(transparent)]
    Module(#[from] ModuleError),
    #[error(transparent)]
    Io(#[from] std::io::Error),
}
```

## Testing Strategy

### Unit Test Structure
```rust
#[cfg(test)]
mod tests {
    use super::*;

    // Test each function in isolation
    #[test]
    fn test_validate_input() {
        // Given
        let input = "test data";
        
        // When
        let result = validate_input(input);
        
        // Then
        assert!(result.is_ok());
    }

    // Use property-based testing for complex logic
    #[quickcheck]
    fn prop_parse_never_panics(input: String) -> bool {
        parse_user_data(&input).is_ok() || parse_user_data(&input).is_err()
    }
}
```

### Mock Dependencies
```rust
// Define trait for external dependencies
trait Database {
    fn get_user(&self, id: u64) -> Result<User, DbError>;
}

// Create mock for testing
#[cfg(test)]
struct MockDatabase {
    users: HashMap<u64, User>,
}

#[cfg(test)]
impl Database for MockDatabase {
    fn get_user(&self, id: u64) -> Result<User, DbError> {
        self.users.get(&id).cloned().ok_or(DbError::NotFound)
    }
}
```

## Code Review Checklist

When reviewing or writing code, ensure:

- [ ] **Functional core / imperative shell**: No function mixes computation with I/O
- [ ] Pure functions have no side effects (`&mut`, file I/O, logging, state mutation)
- [ ] Shell functions only orchestrate—calling I/O then pure functions then I/O
- [ ] Functions are under 20 lines
- [ ] Each function has a single, clear purpose
- [ ] Dependencies are injected, not hardcoded
- [ ] Error types are specific and informative
- [ ] Tests exist for each public function
- [ ] Pure functions are tested with simple input/output assertions (no mocks)
- [ ] Complex functions are decomposed into smaller ones
- [ ] Traits are used for polymorphic behavior
- [ ] State mutations are minimized

## Refactoring Example: Applying Functional Core, Imperative Shell

### Before (Monolithic — mixed I/O and computation)
```rust
fn process_order(order_id: u64) -> Result<(), Error> {
    let conn = get_db_connection()?;
    let order = conn.query("SELECT * FROM orders WHERE id = ?", &[order_id])?;
    if order.status != "pending" {
        return Err(Error::InvalidStatus);
    }
    let items = conn.query("SELECT * FROM order_items WHERE order_id = ?", &[order_id])?;
    let total = items.iter().map(|i| i.price * i.quantity).sum();
    if total > 1000.0 {
        let discount = total * 0.1;
        let final_total = total - discount;
        conn.execute("UPDATE orders SET total = ?, discount = ? WHERE id = ?", 
                     &[final_total, discount, order_id])?;
    } else {
        conn.execute("UPDATE orders SET total = ? WHERE id = ?", &[total, order_id])?;
    }
    conn.execute("UPDATE orders SET status = 'processed' WHERE id = ?", &[order_id])?;
    send_email(&order.customer_email, "Order processed")?;
    Ok(())
}
```

### After (Functional core + imperative shell)
```rust
// Domain types
struct Order { id: u64, status: Status, customer_email: String }
struct OrderItem { price: f64, quantity: u32 }
struct PricingResult { total: f64, discount: f64 }

// Pure business logic
fn calculate_pricing(items: &[OrderItem]) -> PricingResult {
    let total: f64 = items.iter().map(|i| i.price * f64::from(i.quantity)).sum();
    let discount = if total > 1000.0 { total * 0.1 } else { 0.0 };
    PricingResult { total: total - discount, discount }
}

fn validate_order_status(order: &Order) -> Result<(), DomainError> {
    match order.status {
        Status::Pending => Ok(()),
        _ => Err(DomainError::InvalidStatus(order.status)),
    }
}

// Repository trait
trait OrderRepository {
    fn get_order(&self, id: u64) -> Result<Order, RepoError>;
    fn get_order_items(&self, order_id: u64) -> Result<Vec<OrderItem>, RepoError>;
    fn update_order_pricing(&self, id: u64, pricing: &PricingResult) -> Result<(), RepoError>;
    fn update_order_status(&self, id: u64, status: Status) -> Result<(), RepoError>;
}

// Notification trait
trait NotificationService {
    fn send_order_confirmation(&self, email: &str) -> Result<(), NotificationError>;
}

// Composed service
struct OrderService<R: OrderRepository, N: NotificationService> {
    repo: R,
    notifier: N,
}

impl<R: OrderRepository, N: NotificationService> OrderService<R, N> {
    fn process_order(&self, order_id: u64) -> Result<(), ServiceError> {
        let order = self.repo.get_order(order_id)?;
        validate_order_status(&order)?;
        
        let items = self.repo.get_order_items(order_id)?;
        let pricing = calculate_pricing(&items);
        
        self.repo.update_order_pricing(order_id, &pricing)?;
        self.repo.update_order_status(order_id, Status::Processed)?;
        self.notifier.send_order_confirmation(&order.customer_email)?;
        
        Ok(())
    }
}
```

## Tiger Style: Safety Practices

### Assertions and Invariants
```rust
// Assert function arguments
pub fn process_batch(items: &[Item], batch_size: u32) -> Result<(), Error> {
    debug_assert!(!items.is_empty(), "items must not be empty");
    debug_assert!(batch_size > 0, "batch_size must be positive");
    debug_assert!(batch_size <= 1000, "batch_size must not exceed 1000");
    // ... implementation
}

// Assert return values and invariants
fn calculate_total(prices: &[f64]) -> f64 {
    let total: f64 = prices.iter().sum();
    debug_assert!(total >= 0.0, "total must be non-negative");
    total
}
```

### Fixed Limits
```rust
// Set explicit bounds on loops and data structures
const MAX_ITERATIONS: u32 = 10_000;
const MAX_QUEUE_SIZE: usize = 1000;

fn process_with_limit(items: impl Iterator<Item = Item>) -> Result<(), Error> {
    for (i, item) in items.enumerate() {
        if i >= MAX_ITERATIONS as usize {
            return Err(Error::LimitExceeded("max iterations reached"));
        }
        // ... process item
    }
    Ok(())
}
```

### Explicit Types
```rust
// Prefer explicitly sized types over architecture-dependent ones
struct Message {
    id: u64,           // Not usize
    payload_size: u32, // Not usize
    flags: u8,
}
```

## Tiger Style: Performance Practices

### Napkin Math Example
```rust
// Before implementing a cache, estimate its impact:
// - 1000 requests/second
// - Average cache hit saves 10ms
// - 80% hit rate expected
// - Savings: 1000 * 0.8 * 10ms = 8 seconds of latency saved per second
// - Memory cost: 1000 entries * 1KB average = 1MB
// Conclusion: Worth implementing
```

### Batch Operations
```rust
// Batch I/O operations to amortize overhead
async fn save_records(records: &[Record], db: &Database) -> Result<(), Error> {
    const BATCH_SIZE: usize = 100;
    for chunk in records.chunks(BATCH_SIZE) {
        db.insert_batch(chunk).await?;
    }
    Ok(())
}
```

## Summary

Always strive to write code that is:
1. **Separated**: Pure functional core for computation, imperative shell for I/O—never mixed
2. **Safe**: Use assertions, fixed limits, and explicit types (Tiger Style)
3. **Modular**: Small, focused functions that do one thing
4. **Composable**: Pure functions that can be combined to build complex behavior
5. **Testable**: Pure core functions tested with simple assertions, shell functions tested with integration tests
6. **Performant**: Consider performance early, use napkin math, batch operations

Remember: If a function needs mocking to test, it's mixing core and shell. Split it!