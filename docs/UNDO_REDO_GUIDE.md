# Undo/Redo System Guide

This guide explains the undo/redo functionality in Seaglass, which is powered by the CommandHistory system.

## Overview

Seaglass provides comprehensive undo/redo functionality for all major operations through a command-based system. Every action that modifies the pipeline state is executed as a command that can be undone and redone.

## User Interface

### 1. Undo/Redo Buttons

Located in the menu bar, the undo/redo buttons use browser-style navigation icons:
- **◀** (Back arrow) - Undo last command
- **▶** (Forward arrow) - Redo last undone command

The buttons show:
- Disabled state when no commands are available to undo/redo
- Tooltips on hover showing what will be undone/redone
- Visual feedback when clicked

### 2. Keyboard Shortcuts

| Shortcut | Action |
|----------|--------|
| `Ctrl+Z` | Undo last command |
| `Ctrl+Shift+Z` | Redo last undone command |
| `Ctrl+Alt+Z` | Multiple undo (5 commands) |
| `Ctrl+Alt+Shift+Z` | Multiple redo (5 commands) |

### 3. Command History Panel

Access the full command history timeline:
- Click the **📊 Timeline** button in the menu bar
- Or use `Ctrl+Shift+H` keyboard shortcut

The panel shows:
- Complete command history with timestamps
- Current position in history
- Ability to jump to any point in history
- Export history for debugging or audit purposes

## Supported Operations

All major operations support undo/redo:

### Node Operations
- Add node
- Delete node
- Modify node properties
- Move node position

### Transformation Operations  
- Add transformation
- Remove transformation
- Modify transformation parameters
- Reorder transformations

### Connection Operations
- Create connections between nodes
- Delete connections

### Data Operations
- Import data
- Apply transformations
- Clear data

### Validation Operations
- Add/remove validation rules
- Modify validation parameters

## How It Works

1. **Command Pattern**: Every operation is encapsulated as a Command object with:
   - `execute()` - Performs the operation
   - `undo()` - Reverses the operation
   - `description()` - Human-readable description

2. **State Preservation**: Commands store the state before and after execution, allowing perfect reversal

3. **History Stack**: CommandHistory maintains:
   - Stack of executed commands
   - Stack of undone commands
   - Current position pointer

4. **Atomic Operations**: Commands are atomic - they either fully succeed or fully fail

## Command Types

### Basic Commands
- `AddNodeCommand` - Adds a new node
- `DeleteNodeCommand` - Removes a node
- `ModifyNodeCommand` - Changes node properties

### Transformation Commands
- `AddTransformationCommand` - Adds transformation to node
- `RemoveTransformationCommand` - Removes transformation
- `ModifyTransformationCommand` - Updates transformation

### Bulk Commands
- `BatchCommand` - Groups multiple commands
- `DeleteMultipleNodesCommand` - Removes multiple nodes

### Pipeline Commands
- `ClearPipelineCommand` - Clears entire pipeline
- `ImportPipelineCommand` - Imports pipeline configuration

## Best Practices

1. **Granular Commands**: Keep commands focused on single operations
2. **Meaningful Descriptions**: Provide clear descriptions for user feedback
3. **State Validation**: Validate state before and after operations
4. **Error Handling**: Handle failures gracefully without corrupting history

## Implementation Example

```rust
// Creating a command
let command = AddNodeCommand::new("New Node");
execute_command(command, &mut history_radio, &mut pipeline_radio)?;

// The command is automatically added to history and can be undone

// Undo
history_radio.write().undo(&mut pipeline_radio)?;

// Redo
history_radio.write().redo(&mut pipeline_radio)?;
```

## Limitations

- History is limited to 100 commands (configurable)
- History is cleared on page refresh (not persisted)
- Some operations may not be perfectly reversible (e.g., data loss from transformations)

## Future Enhancements

- Persistent history across sessions
- Branching history (like Git)
- Command macros for common sequences
- Visual history diff viewer
- Collaborative undo/redo