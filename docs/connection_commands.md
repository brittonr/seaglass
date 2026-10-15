# Connection Commands Documentation

## Overview

The Seaglass pipeline editor supports undoable connection operations between nodes. Connections define the flow of data through the pipeline by specifying which node's output feeds into another node's input.

## Implementation

### Core Commands

1. **CreateConnectionCommand** (`src/commands/node_commands.rs`)
   - Creates a connection from one node to another
   - Stores the previous input source for undo capability
   - Validates that both nodes exist before creating the connection

2. **DeleteConnectionCommand** (`src/commands/node_commands.rs`)
   - Removes a connection from a node (resets to file source)
   - Only operates on nodes that have actual connections
   - Stores the previous connection for undo

3. **ChangeNodeInputSourceCommand** (`src/commands/node_commands.rs`)
   - General-purpose command for changing a node's input source
   - Validates circular dependencies before making changes
   - Supports merging for rapid changes within 500ms

### Integration Layer

The `command_integration.rs` service provides convenient functions:

```rust
/// Create a connection using the command system
pub fn create_connection_with_command(
    from_node_id: String,
    to_node_id: String,
    pipeline_radio: &mut Radio<Pipeline, DataChannel>,
    history_radio: &mut Radio<CommandHistory, DataChannel>,
) -> Result<(), ServiceError>

/// Delete a connection using the command system
pub fn delete_connection_with_command(
    node_id: String,
    pipeline_radio: &mut Radio<Pipeline, DataChannel>,
    history_radio: &mut Radio<CommandHistory, DataChannel>,
) -> Result<(), ServiceError>
```

### UI Integration

#### Flow View (`src/flow.rs`)
- Visual connection creation via drag-and-drop between ports
- Uses `handle_port_connection` to determine when a valid connection is made
- Executes `CreateConnectionCommand` when user completes a connection

#### Node Component (`src/components/nodecomp.rs`)
- Dropdown for selecting input sources
- Uses `ChangeNodeInputSourceCommand` for all input source changes
- Automatically reapplies transformations after connection changes

## Connection Model

In Seaglass, connections are represented by the `input_source` field on nodes:
- `"file"` - Node reads from the uploaded file
- `"original"` - Node reads from the original data
- `"node_123"` - Node reads from the output of node with ID "123"

## Validation

The system prevents circular dependencies:
- Before creating a connection, checks if it would create a cycle
- Uses depth-first search to detect potential cycles
- Returns an error if circular dependency is detected

## Usage Examples

### Creating a Connection Programmatically
```rust
use crate::services::command_integration::create_connection_with_command;

// Connect output of node1 to input of node2
create_connection_with_command(
    "node_123".to_string(),
    "node_456".to_string(),
    &mut pipeline_radio,
    &mut history_radio,
)?;
```

### Deleting a Connection
```rust
use crate::services::command_integration::delete_connection_with_command;

// Remove connection from node2 (resets to file source)
delete_connection_with_command(
    "node_456".to_string(),
    &mut pipeline_radio,
    &mut history_radio,
)?;
```

### Visual Connection Creation
1. User clicks on output port of source node
2. Drag line appears following mouse
3. Line snaps to input ports when nearby
4. Releasing on valid input port creates connection
5. Connection is created via command system (undoable)

## Command History Integration

All connection operations are fully integrated with the command history system:
- Undo/Redo support via Ctrl+Z/Ctrl+Shift+Z
- Commands appear in command history panel
- Descriptions clearly indicate what changed

## Future Enhancements

1. **Multi-select connections** - Create/delete multiple connections at once
2. **Connection validation** - Validate data compatibility between connected nodes
3. **Connection styling** - Visual indicators for data flow volume or errors
4. **Quick disconnect** - Right-click menu on connections for quick deletion