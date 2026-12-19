use super::*;

fn stored_preset(name: &str) -> StoredPreset {
    StoredPreset {
        info: PresetInfo::new_at(name, 1),
        layout_data: format!("layout:{name}"),
        panel_configs: None,
    }
}

#[test]
fn memory_storage_lists_names_in_order() {
    let storage = MemoryPresetStorage::with_presets(vec![
        stored_preset("gamma"),
        stored_preset("alpha"),
        stored_preset("beta"),
    ]);

    let preset_names: Vec<String> = storage
        .list_presets()
        .unwrap()
        .into_iter()
        .map(|preset| preset.name)
        .collect();

    assert_eq!(preset_names, vec!["alpha", "beta", "gamma"]);
}

#[test]
fn builtin_rename_rejects_without_creating_a_second_preset() {
    let mut builtin = stored_preset("builtin");
    builtin.info.is_builtin = true;
    let mut storage = MemoryPresetStorage::with_presets(vec![builtin]);

    let error = storage
        .rename_preset_at(
            PresetNames {
                source: "builtin",
                destination: "renamed",
            },
            2,
        )
        .expect_err("built-in presets cannot be renamed");

    assert!(matches!(error, PresetStorageError::InvalidName(_)));
    assert!(storage.load_preset("builtin").unwrap().info.is_builtin);
    assert!(matches!(
        storage.load_preset("renamed"),
        Err(PresetStorageError::NotFound(_))
    ));
    assert_eq!(storage.get_storage_stats().unwrap().preset_count, 1);
}

#[test]
fn rename_collision_preserves_both_original_entries() {
    let mut storage = MemoryPresetStorage::with_presets(vec![
        stored_preset("source"),
        stored_preset("destination"),
    ]);

    let error = storage
        .rename_preset_at(
            PresetNames {
                source: "source",
                destination: "destination",
            },
            2,
        )
        .expect_err("renaming must not overwrite an existing preset");

    assert!(matches!(error, PresetStorageError::InvalidName(_)));
    assert_eq!(storage.load_preset("source").unwrap().layout_data, "layout:source");
    assert_eq!(
        storage.load_preset("destination").unwrap().layout_data,
        "layout:destination"
    );
}

#[test]
fn memory_rename_updates_timestamp_without_replacing_source_on_same_name() {
    let mut storage = MemoryPresetStorage::with_presets(vec![stored_preset("source")]);
    storage
        .rename_preset_at(
            PresetNames {
                source: "source",
                destination: "source",
            },
            2,
        )
        .expect("same-name rename is an unchanged preset");
    assert_eq!(storage.load_preset("source").unwrap().info.modified_at, 1);

    storage
        .rename_preset_at(
            PresetNames {
                source: "source",
                destination: "renamed",
            },
            3,
        )
        .expect("rename should move the preset");
    let renamed = storage.load_preset("renamed").unwrap();
    assert_eq!(renamed.info.created_at, 1);
    assert_eq!(renamed.info.modified_at, 3);
    assert_eq!(renamed.layout_data, "layout:source");
    assert!(matches!(
        storage.load_preset("source"),
        Err(PresetStorageError::NotFound(_))
    ));
}

#[test]
fn derived_duplicate_preserves_source_and_rejects_existing_target() {
    let mut source = stored_preset("source");
    source.info.is_builtin = true;
    let mut storage = MemoryPresetStorage::with_presets(vec![source]);
    storage
        .duplicate_preset_at(
            PresetNames {
                source: "source",
                destination: "copy",
            },
            4,
        )
        .expect("built-in source can be duplicated");
    let duplicate = storage.load_preset("copy").unwrap();
    assert!(!duplicate.info.is_builtin);
    assert_eq!(duplicate.info.created_at, 4);
    assert_eq!(duplicate.info.modified_at, 4);
    assert!(storage.load_preset("source").unwrap().info.is_builtin);

    let error = storage
        .duplicate_preset_at(
            PresetNames {
                source: "source",
                destination: "copy",
            },
            5,
        )
        .expect_err("duplicate must not replace an existing preset");
    assert!(matches!(error, PresetStorageError::InvalidName(_)));
    assert_eq!(storage.load_preset("copy").unwrap().info.created_at, 4);
}

#[test]
fn absent_provider_does_not_report_zero_as_live_storage_stats() {
    let storage = NoopPresetStorage;

    assert!(matches!(
        storage.get_storage_stats(),
        Err(PresetStorageError::StorageUnavailable(_))
    ));
}
