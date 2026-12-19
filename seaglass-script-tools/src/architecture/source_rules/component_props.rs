//! A100: UI components take frames as `FrameHandle` (pointer equality), never `SharedDataFrame`,
//! so Dioxus prop comparison stays O(1) and does not compare whole frames.

const SCOPED_PREFIXES: &[&str] = &["seaglass-web/src/", "seaglass-ui/src/"];
const FORBIDDEN_TYPE: &str = "SharedDataFrame";
const COMPONENT_ATTRIBUTE: &str = "component";
const DERIVE_ATTRIBUTE: &str = "derive";
const PROPS_DERIVE: &str = "Props";
const ITEM_STACK_CAPACITY: usize = 64;

pub(super) fn findings(file: &super::SourceFile) -> Vec<super::Finding> {
    let scoped = SCOPED_PREFIXES
        .iter()
        .any(|prefix| file.path.starts_with(prefix));
    if !scoped || !file.text.contains(FORBIDDEN_TYPE) {
        return Vec::new();
    }
    let Ok(parsed) = syn::parse_file(&file.text) else {
        return Vec::new();
    };
    offending_items(&parsed.items)
        .into_iter()
        .map(|(kind, name)| {
            super::finding(
                super::Rule::ComponentFrameProp,
                &file.path,
                declaration_line(&file.text, kind, &name),
                format!(
                    "{kind} `{name}` takes SharedDataFrame as a prop; pass FrameHandle instead"
                ),
            )
        })
        .collect()
}

/// `(kind, name)` of components and Props structs whose inputs mention `SharedDataFrame`.
pub(super) fn offending_items(items: &[syn::Item]) -> Vec<(&'static str, String)> {
    let mut offending = Vec::with_capacity(ITEM_STACK_CAPACITY);
    let mut pending: Vec<&syn::Item> = Vec::with_capacity(ITEM_STACK_CAPACITY);
    pending.extend(items.iter());
    while let Some(item) = pending.pop() {
        match item {
            syn::Item::Mod(module) => {
                if let Some((_, nested)) = &module.content {
                    pending.extend(nested.iter());
                }
            }
            syn::Item::Fn(function) if has_attribute(&function.attrs, COMPONENT_ATTRIBUTE) => {
                let takes_frame = function.sig.inputs.iter().any(|input| match input {
                    syn::FnArg::Typed(typed) => mentions_forbidden_type(&typed.ty),
                    syn::FnArg::Receiver(_) => false,
                });
                if takes_frame {
                    offending.push(("component", function.sig.ident.to_string()));
                }
            }
            syn::Item::Struct(structure) if derives_props(&structure.attrs) => {
                if structure
                    .fields
                    .iter()
                    .any(|field| mentions_forbidden_type(&field.ty))
                {
                    offending.push(("props struct", structure.ident.to_string()));
                }
            }
            _ => {}
        }
    }
    offending.sort();
    offending
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "pinned compiler lacks const support for the str/slice/iterator operations this helper uses"
    )
)]
fn has_attribute(attrs: &[syn::Attribute], name: &str) -> bool {
    attrs.iter().any(|attr| {
        attr.path()
            .segments
            .last()
            .is_some_and(|segment| segment.ident == name)
    })
}

#[cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    allow(
        tigerstyle::missing_const_fn,
        reason = "pinned compiler lacks const support for the str/slice/iterator operations this helper uses"
    )
)]
fn derives_props(attrs: &[syn::Attribute]) -> bool {
    attrs.iter().any(|attr| match &attr.meta {
        syn::Meta::List(list) if list.path.is_ident(DERIVE_ATTRIBUTE) => {
            list.tokens.to_string().contains(PROPS_DERIVE)
        }
        _ => false,
    })
}

/// Walks a type without recursion and reports whether any path segment names the frame type.
pub(super) fn mentions_forbidden_type(ty: &syn::Type) -> bool {
    let mut pending: Vec<&syn::Type> = Vec::with_capacity(ITEM_STACK_CAPACITY);
    pending.push(ty);
    while let Some(current) = pending.pop() {
        match current {
            syn::Type::Path(path) => {
                for segment in &path.path.segments {
                    if segment.ident == FORBIDDEN_TYPE {
                        return true;
                    }
                    if let syn::PathArguments::AngleBracketed(arguments) = &segment.arguments {
                        pending.extend(arguments.args.iter().filter_map(
                            |argument| match argument {
                                syn::GenericArgument::Type(inner) => Some(inner),
                                _ => None,
                            },
                        ));
                    }
                }
            }
            syn::Type::Reference(reference) => pending.push(&reference.elem),
            syn::Type::Slice(slice) => pending.push(&slice.elem),
            syn::Type::Array(array) => pending.push(&array.elem),
            syn::Type::Paren(paren) => pending.push(&paren.elem),
            syn::Type::Group(group) => pending.push(&group.elem),
            syn::Type::Ptr(pointer) => pending.push(&pointer.elem),
            syn::Type::Tuple(tuple) => pending.extend(tuple.elems.iter()),
            _ => {}
        }
    }
    false
}

fn declaration_line(text: &str, kind: &str, name: &str) -> Option<usize> {
    let needle = if kind == "component" {
        format!("fn {name}")
    } else {
        format!("struct {name}")
    };
    text.lines()
        .position(|line| line.contains(&needle))
        .map(super::line_number)
}
