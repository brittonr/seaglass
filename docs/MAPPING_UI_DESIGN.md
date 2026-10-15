# Mapping UI Component Design

## Overview

The mapping UI provides a visual interface for creating, editing, and managing field mappings between source and target data schemas. This document outlines the design for Dioxus-based UI components that integrate with Seaglass's existing architecture.

## Component Architecture

### 1. MappingEditor (Main Component)

The root component that manages the overall mapping workflow.

```rust
#[component]
fn MappingEditor() -> Element {
    let radio = use_radio::<MappingState, MappingChannel>(MappingChannel::Updated);
    let mapping_state = radio.read();
    
    rsx! {
        div { class: "mapping-editor",
            MappingToolbar { radio: radio.clone() }
            div { class: "mapping-workspace",
                SchemaPanel { 
                    side: "source",
                    schema: mapping_state.source_schema.clone(),
                    radio: radio.clone()
                }
                MappingCanvas { 
                    mappings: mapping_state.mappings.clone(),
                    radio: radio.clone()
                }
                SchemaPanel { 
                    side: "target",
                    schema: mapping_state.target_schema.clone(),
                    radio: radio.clone()
                }
            }
            MappingDetails { 
                selected: mapping_state.selected_mapping.clone(),
                radio: radio.clone()
            }
        }
    }
}
```

### 2. SchemaPanel

Displays source or target schema fields with search and filtering.

```rust
#[component]
fn SchemaPanel(side: &'static str, schema: Schema, radio: Radio<MappingState>) -> Element {
    let search = use_signal(|| String::new());
    
    rsx! {
        div { class: "schema-panel {side}",
            div { class: "schema-header",
                h3 { "{side.to_uppercase()} Schema" }
                input {
                    class: "schema-search",
                    placeholder: "Search fields...",
                    oninput: move |e| search.set(e.value())
                }
            }
            div { class: "schema-fields",
                for field in schema.fields.iter().filter(|f| 
                    f.name.contains(&*search.read())
                ) {
                    FieldItem {
                        field: field.clone(),
                        side: side,
                        radio: radio.clone()
                    }
                }
            }
        }
    }
}
```

### 3. MappingCanvas

Visual canvas showing connections between fields.

```rust
#[component]
fn MappingCanvas(mappings: Vec<FieldMapping>, radio: Radio<MappingState>) -> Element {
    rsx! {
        div { class: "mapping-canvas",
            svg { class: "mapping-connections",
                width: "100%",
                height: "100%",
                for mapping in mappings.iter() {
                    MappingConnection {
                        mapping: mapping.clone(),
                        radio: radio.clone()
                    }
                }
            }
            div { class: "mapping-drop-zone",
                ondrop: move |evt| handle_field_drop(evt, radio.clone()),
                ondragover: |evt| evt.prevent_default(),
                
                if mappings.is_empty() {
                    div { class: "empty-state",
                        "Drag fields here to create mappings"
                    }
                }
            }
        }
    }
}
```

### 4. FieldItem

Draggable field item in schema panels.

```rust
#[component]
fn FieldItem(field: Field, side: &'static str, radio: Radio<MappingState>) -> Element {
    let is_mapped = use_memo(move || {
        let state = radio.read();
        state.mappings.iter().any(|m| 
            (side == "source" && m.source_field.contains(&field.name)) ||
            (side == "target" && m.target_field == field.name)
        )
    });
    
    rsx! {
        div {
            class: "field-item {if is_mapped() { \"mapped\" } else { \"\" }}",
            draggable: true,
            ondragstart: move |evt| {
                evt.data.set_data("field", &field.name);
                evt.data.set_data("side", side);
            },
            
            span { class: "field-icon {field.data_type}", }
            span { class: "field-name", "{field.name}" }
            span { class: "field-type", "{field.data_type}" }
        }
    }
}
```

### 5. MappingDetails

Panel for editing selected mapping properties.

```rust
#[component]
fn MappingDetails(selected: Option<usize>, radio: Radio<MappingState>) -> Element {
    let Some(idx) = selected else {
        return rsx! {
            div { class: "mapping-details empty",
                "Select a mapping to edit"
            }
        };
    };
    
    let state = radio.read();
    let Some(mapping) = state.mappings.get(idx) else {
        return rsx! { div {} };
    };
    
    rsx! {
        div { class: "mapping-details",
            h3 { "Mapping Details" }
            
            div { class: "detail-group",
                label { "Source Field(s)" }
                div { class: "source-fields",
                    for field in mapping.source_field.to_vec() {
                        span { class: "field-tag", "{field}" }
                    }
                }
            }
            
            div { class: "detail-group",
                label { "Target Field" }
                input {
                    value: "{mapping.target_field}",
                    onchange: move |evt| update_target_field(idx, evt.value(), radio.clone())
                }
            }
            
            TransformSelector {
                current: mapping.transform.clone(),
                on_change: move |t| update_transform(idx, t, radio.clone()),
                radio: radio.clone()
            }
            
            if let Some(params) = transform_params_for(&mapping.transform) {
                TransformParameters {
                    transform_type: mapping.transform.clone(),
                    params: mapping.params.clone(),
                    on_update: move |p| update_params(idx, p, radio.clone())
                }
            }
        }
    }
}
```

### 6. TransformSelector

Dropdown for selecting transformation types.

```rust
#[component]
fn TransformSelector(
    current: String, 
    on_change: EventHandler<String>,
    radio: Radio<MappingState>
) -> Element {
    let transforms = use_memo(|| {
        vec![
            ("none", "Direct Mapping"),
            ("upper", "Uppercase"),
            ("lower", "Lowercase"),
            ("trim", "Trim"),
            ("split", "Split"),
            ("concat", "Concatenate"),
            ("value_map", "Value Map"),
            ("date_format", "Date Format"),
            ("regex_replace", "Regex Replace"),
        ]
    });
    
    rsx! {
        div { class: "transform-selector",
            label { "Transformation" }
            select {
                value: "{current}",
                onchange: move |evt| on_change.call(evt.value()),
                
                for (value, label) in transforms() {
                    option { value: "{value}", "{label}" }
                }
            }
        }
    }
}
```

## State Management

### MappingState

```rust
#[derive(Clone, Debug, Default)]
pub struct MappingState {
    pub document: Option<MappingDocument>,
    pub source_schema: Schema,
    pub target_schema: Schema,
    pub mappings: Vec<FieldMapping>,
    pub selected_mapping: Option<usize>,
    pub validation_errors: Vec<ValidationError>,
}
```

### MappingChannel

```rust
#[derive(Clone, Debug)]
pub enum MappingChannel {
    Updated,
    MappingAdded,
    MappingRemoved(usize),
    MappingSelected(Option<usize>),
    SchemaLoaded { side: String },
    ValidationTriggered,
}
```

## UI Features

### 1. Drag & Drop
- Drag fields from source/target panels
- Drop to create new mappings
- Visual feedback during drag

### 2. Visual Connections
- SVG lines connecting mapped fields
- Color coding by transform type
- Highlight on hover/selection

### 3. Search & Filter
- Search fields by name
- Filter by data type
- Show only mapped/unmapped fields

### 4. Import/Export
- Load mapping from file
- Save current mappings
- Generate from schemas

### 5. Validation
- Real-time validation feedback
- Highlight errors visually
- Detailed error messages

### 6. Preview
- Show sample transformations
- Test with sample data
- Side-by-side comparison

## Integration with Seaglass

### 1. Pipeline Node Integration

```rust
// Add mapping node to pipeline
let mapping_node = PipelineNode {
    id: generate_id(),
    transformations: vec![
        Transformation {
            transformation_type: "Mapping".to_string(),
            params: hashmap! {
                "mapping_source" => "inline",
                "mapping_content" => serde_json::to_string(&mapping_doc)?
            },
            ..Default::default()
        }
    ],
    ..Default::default()
};
```

### 2. Toolbar Actions

```rust
fn MappingToolbar(radio: Radio<MappingState>) -> Element {
    rsx! {
        div { class: "mapping-toolbar",
            button {
                onclick: move |_| import_mapping(radio.clone()),
                "Import Mapping"
            }
            button {
                onclick: move |_| export_mapping(radio.clone()),
                "Export Mapping"
            }
            button {
                onclick: move |_| generate_template(radio.clone()),
                "Generate Template"
            }
            button {
                onclick: move |_| validate_mapping(radio.clone()),
                "Validate"
            }
            button {
                onclick: move |_| preview_mapping(radio.clone()),
                "Preview"
            }
        }
    }
}
```

## Styling

### CSS Classes

```css
.mapping-editor {
    display: flex;
    flex-direction: column;
    height: 100%;
}

.mapping-workspace {
    display: grid;
    grid-template-columns: 1fr 2fr 1fr;
    gap: 1rem;
    flex: 1;
}

.schema-panel {
    background: var(--panel-bg);
    border-radius: 8px;
    padding: 1rem;
    overflow: hidden;
    display: flex;
    flex-direction: column;
}

.field-item {
    padding: 0.5rem;
    margin: 0.25rem 0;
    border-radius: 4px;
    cursor: grab;
    transition: all 0.2s;
}

.field-item.mapped {
    background: var(--mapped-bg);
    opacity: 0.7;
}

.field-item:hover {
    background: var(--hover-bg);
}

.mapping-canvas {
    position: relative;
    background: var(--canvas-bg);
    border-radius: 8px;
}

.mapping-connection {
    stroke: var(--connection-color);
    stroke-width: 2;
    fill: none;
}

.mapping-connection:hover {
    stroke: var(--connection-hover);
    stroke-width: 3;
}
```

## Future Enhancements

1. **Auto-mapping**: Suggest mappings based on field names/types
2. **Bulk Operations**: Apply transforms to multiple fields
3. **Undo/Redo**: Track mapping history
4. **Collaborative Editing**: Share mappings in real-time
5. **AI Assistance**: Generate mappings from examples
6. **Testing Suite**: Built-in data validation and testing