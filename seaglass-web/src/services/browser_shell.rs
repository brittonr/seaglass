//! Shared browser-shell helpers for typed DOM and clipboard access.

/// Map persisted terminal theme names to the root `data-theme` attribute value.
#[cfg(any(target_arch = "wasm32", test))]
pub fn root_data_theme_attr(saved_theme: &str) -> Option<&'static str> {
    match saved_theme {
        "dark" => Some("dark-terminal"),
        "retro" => Some("retro-terminal"),
        _ => None,
    }
}

#[cfg(target_arch = "wasm32")]
pub fn set_data_theme_attribute(
    element: &web_sys::Element,
    attr_value: Option<&str>,
) -> Result<(), wasm_bindgen::JsValue> {
    match attr_value {
        None => element.remove_attribute("data-theme"),
        Some(value) => element.set_attribute("data-theme", value),
    }
}

#[cfg(target_arch = "wasm32")]
#[allow(dead_code)]
pub fn read_data_theme_attribute(element: &web_sys::Element) -> Option<String> {
    element.get_attribute("data-theme")
}

#[cfg(target_arch = "wasm32")]
pub async fn write_text_with_clipboard(
    clipboard: &web_sys::Clipboard,
    content: &str,
) -> Result<(), wasm_bindgen::JsValue> {
    use wasm_bindgen_futures::JsFuture;

    JsFuture::from(clipboard.write_text(content))
        .await
        .map(|_| ())
}

#[cfg(target_arch = "wasm32")]
pub fn local_storage_from_window() -> Result<web_sys::Storage, &'static str> {
    let window = web_sys::window().ok_or("No window object available")?;
    window
        .local_storage()
        .map_err(|_| "Failed to access localStorage")?
        .ok_or("LocalStorage not available")
}

#[cfg(target_arch = "wasm32")]
pub fn set_storage_json(
    storage: &web_sys::Storage,
    key: &str,
    json_value: &str,
) -> Result<(), &'static str> {
    storage
        .set_item(key, json_value)
        .map_err(|_| "Failed to set item in localStorage")
}

#[cfg(target_arch = "wasm32")]
pub fn get_storage_json(
    storage: &web_sys::Storage,
    key: &str,
) -> Result<Option<String>, &'static str> {
    storage
        .get_item(key)
        .map_err(|_| "Failed to get item from localStorage")
}

#[cfg(target_arch = "wasm32")]
pub fn remove_storage_key(storage: &web_sys::Storage, key: &str) -> Result<(), &'static str> {
    storage
        .remove_item(key)
        .map_err(|_| "Failed to remove item from localStorage")
}

#[cfg(target_arch = "wasm32")]
pub fn clear_storage(storage: &web_sys::Storage) -> Result<(), &'static str> {
    storage.clear().map_err(|_| "Failed to clear localStorage")
}

#[cfg(target_arch = "wasm32")]
#[allow(dead_code)]
pub fn list_storage_keys(storage: &web_sys::Storage) -> Result<Vec<String>, &'static str> {
    let length = storage
        .length()
        .map_err(|_| "Failed to get localStorage length")?;
    let mut keys = Vec::new();
    for index in 0..length {
        if let Some(key) = storage
            .key(index)
            .map_err(|_| "Failed to read localStorage key")?
        {
            keys.push(key);
        }
    }
    keys.sort();
    Ok(keys)
}

#[cfg(target_arch = "wasm32")]
#[allow(dead_code)]
pub fn migrate_storage_key(
    storage: &web_sys::Storage,
    old_key: &str,
    new_key: &str,
) -> Result<bool, &'static str> {
    if get_storage_json(storage, new_key)?.is_some() {
        return Ok(false);
    }

    let Some(value) = get_storage_json(storage, old_key)? else {
        return Ok(false);
    };

    set_storage_json(storage, new_key, &value)?;
    remove_storage_key(storage, old_key)?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::root_data_theme_attr;

    #[test]
    fn persisted_theme_maps_to_root_attribute() {
        assert_eq!(root_data_theme_attr("dark"), Some("dark-terminal"));
        assert_eq!(root_data_theme_attr("retro"), Some("retro-terminal"));
        assert_eq!(root_data_theme_attr("light"), None);
        assert_eq!(root_data_theme_attr("unknown"), None);
    }
}

#[cfg(all(test, target_arch = "wasm32"))]
mod wasm_tests {
    use super::{
        clear_storage, get_storage_json, list_storage_keys, migrate_storage_key,
        read_data_theme_attribute, remove_storage_key, set_data_theme_attribute, set_storage_json,
        write_text_with_clipboard,
    };
    use wasm_bindgen::prelude::wasm_bindgen;
    use wasm_bindgen::JsCast;
    use wasm_bindgen_test::wasm_bindgen_test;

    #[wasm_bindgen(inline_js = "
export function makeAttributeSpy(initialValue) {
  let value = initialValue ?? null;
  return {
    setAttribute(name, next) {
      if (name === 'data-theme') value = next;
    },
    removeAttribute(name) {
      if (name === 'data-theme') value = null;
    },
    getAttribute(name) {
      return name === 'data-theme' ? value : null;
    },
  };
}

export function makeClipboardSpy() {
  const calls = [];
  return {
    calls,
    writeText(text) {
      calls.push(text);
      return Promise.resolve();
    },
  };
}

export function firstClipboardCall(clipboard) {
  return clipboard.calls[0] ?? null;
}

export function makeRejectingClipboard() {
  return {
    writeText(_text) {
      return Promise.reject(new Error('denied'));
    },
  };
}

export function makeStorageSpy() {
  const values = new Map();
  return {
    get length() {
      return values.size;
    },
    setItem(key, value) {
      values.set(String(key), String(value));
    },
    getItem(key) {
      return values.has(String(key)) ? values.get(String(key)) : null;
    },
    removeItem(key) {
      values.delete(String(key));
    },
    clear() {
      values.clear();
    },
    key(index) {
      return Array.from(values.keys())[index] ?? null;
    },
  };
}

export function makeFailingStorage() {
  return {
    get length() {
      throw new Error('length denied');
    },
    setItem(_key, _value) {
      throw new Error('quota exceeded');
    },
    getItem(_key) {
      throw new Error('read denied');
    },
    removeItem(_key) {
      throw new Error('remove denied');
    },
    clear() {
      throw new Error('clear denied');
    },
    key(_index) {
      throw new Error('key denied');
    },
  };
}
")]
    extern "C" {
        fn makeAttributeSpy(initial_value: Option<&str>) -> wasm_bindgen::JsValue;
        fn makeClipboardSpy() -> wasm_bindgen::JsValue;
        fn firstClipboardCall(clipboard: &wasm_bindgen::JsValue) -> wasm_bindgen::JsValue;
        fn makeRejectingClipboard() -> wasm_bindgen::JsValue;
        fn makeStorageSpy() -> wasm_bindgen::JsValue;
        fn makeFailingStorage() -> wasm_bindgen::JsValue;
    }

    #[wasm_bindgen_test]
    fn root_theme_attribute_helper_sets_and_clears_value() {
        let element: web_sys::Element = makeAttributeSpy(None).unchecked_into();

        set_data_theme_attribute(&element, Some("dark-terminal")).unwrap();
        assert_eq!(
            read_data_theme_attribute(&element).as_deref(),
            Some("dark-terminal")
        );

        set_data_theme_attribute(&element, None).unwrap();
        assert_eq!(read_data_theme_attribute(&element), None);
    }

    #[wasm_bindgen_test(async)]
    async fn clipboard_write_uses_typed_api_when_available() {
        let clipboard_value = makeClipboardSpy();
        let clipboard: web_sys::Clipboard = clipboard_value.clone().unchecked_into();

        write_text_with_clipboard(&clipboard, "copied text")
            .await
            .unwrap();

        assert_eq!(
            firstClipboardCall(&clipboard_value).as_string().as_deref(),
            Some("copied text")
        );
    }

    #[wasm_bindgen_test(async)]
    async fn clipboard_write_surfaces_rejected_promises() {
        let clipboard: web_sys::Clipboard = makeRejectingClipboard().unchecked_into();

        assert!(write_text_with_clipboard(&clipboard, "copied text")
            .await
            .is_err());
    }

    #[wasm_bindgen_test]
    fn storage_helpers_round_trip_list_remove_and_clear() {
        let storage: web_sys::Storage = makeStorageSpy().unchecked_into();

        set_storage_json(&storage, "seaglass:second", "{\"n\":2}").unwrap();
        set_storage_json(&storage, "seaglass:first", "{\"n\":1}").unwrap();

        assert_eq!(
            get_storage_json(&storage, "seaglass:first")
                .unwrap()
                .as_deref(),
            Some("{\"n\":1}")
        );
        assert_eq!(
            list_storage_keys(&storage).unwrap(),
            vec!["seaglass:first".to_string(), "seaglass:second".to_string()]
        );

        remove_storage_key(&storage, "seaglass:first").unwrap();
        assert_eq!(get_storage_json(&storage, "seaglass:first").unwrap(), None);

        clear_storage(&storage).unwrap();
        assert_eq!(list_storage_keys(&storage).unwrap().len(), 0);
    }

    #[wasm_bindgen_test]
    fn storage_helpers_surface_unavailable_and_quota_failures() {
        let storage: web_sys::Storage = makeFailingStorage().unchecked_into();

        assert_eq!(
            set_storage_json(&storage, "seaglass:key", "{}"),
            Err("Failed to set item in localStorage")
        );
        assert_eq!(
            get_storage_json(&storage, "seaglass:key"),
            Err("Failed to get item from localStorage")
        );
        assert_eq!(
            list_storage_keys(&storage),
            Err("Failed to get localStorage length")
        );
        assert_eq!(
            remove_storage_key(&storage, "seaglass:key"),
            Err("Failed to remove item from localStorage")
        );
        assert_eq!(clear_storage(&storage), Err("Failed to clear localStorage"));
    }

    #[wasm_bindgen_test]
    fn storage_failure_does_not_poison_later_successful_retry() {
        let failing_storage: web_sys::Storage = makeFailingStorage().unchecked_into();
        let recovered_storage: web_sys::Storage = makeStorageSpy().unchecked_into();

        assert_eq!(
            set_storage_json(&failing_storage, "seaglass:autosave", "{\"failed\":true}"),
            Err("Failed to set item in localStorage")
        );

        set_storage_json(&recovered_storage, "seaglass:autosave", "{\"ok\":true}").unwrap();
        assert_eq!(
            get_storage_json(&recovered_storage, "seaglass:autosave")
                .unwrap()
                .as_deref(),
            Some("{\"ok\":true}")
        );
    }

    #[wasm_bindgen_test]
    fn storage_key_migration_copies_once_and_preserves_existing_new_value() {
        let storage: web_sys::Storage = makeStorageSpy().unchecked_into();

        set_storage_json(&storage, "seaglass:v1", "old").unwrap();
        assert!(migrate_storage_key(&storage, "seaglass:v1", "seaglass:v2").unwrap());
        assert_eq!(get_storage_json(&storage, "seaglass:v1").unwrap(), None);
        assert_eq!(
            get_storage_json(&storage, "seaglass:v2")
                .unwrap()
                .as_deref(),
            Some("old")
        );

        set_storage_json(&storage, "seaglass:v1", "new-old").unwrap();
        assert!(!migrate_storage_key(&storage, "seaglass:v1", "seaglass:v2").unwrap());
        assert_eq!(
            get_storage_json(&storage, "seaglass:v2")
                .unwrap()
                .as_deref(),
            Some("old")
        );
    }
}
