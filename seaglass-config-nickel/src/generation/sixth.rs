#[cfg(all(test, feature = "registry-contracts"))]
#[test]
fn contract_output_bound_proof() {
    let max_name_bytes = max_transformation_name_bytes_usize();
    let max_entry_count = max_contract_output_entries_usize();
    let max_parameter_count = max_parameters_per_transformation_usize();

    let parameters = (0..max_parameter_count)
        .map(|_| worst_case_param(max_name_bytes))
        .collect::<Vec<_>>();
    let transform_name = worst_case_text(max_name_bytes);
    let metadata = worst_case_metadata(transform_name.clone(), parameters.clone());
    let metadata_list = vec![metadata.clone(); max_entry_count];
    let plugin_name = worst_case_text(max_name_bytes);
    let static_contract = crate::contracts::PIPELINE;

    let params_contract = generate_params_contract(&metadata);
    assert!(
        params_contract.len() <= params_contract_output_cap(&metadata),
        "params contract length {} exceeded cap {}",
        params_contract.len(),
        params_contract_output_cap(&metadata)
    );

    let all_contracts = generate_all_contracts(&metadata_list);
    assert!(
        all_contracts.len() <= all_contracts_output_cap(&metadata_list),
        "all-contracts length {} exceeded cap {}",
        all_contracts.len(),
        all_contracts_output_cap(&metadata_list)
    );

    let looked_up = transformation_contract_source(&transform_name, &metadata_list)
        .expect("worst-case transform should be present");
    assert!(
        looked_up.len() <= params_contract_output_cap(&metadata),
        "lookup contract length {} exceeded cap {}",
        looked_up.len(),
        params_contract_output_cap(&metadata)
    );

    let plugin_contract = generate_plugin_contract(&plugin_name, &parameters);
    assert!(
        plugin_contract.len() <= plugin_contract_output_cap(&plugin_name, &parameters),
        "plugin contract length {} exceeded cap {}",
        plugin_contract.len(),
        plugin_contract_output_cap(&plugin_name, &parameters)
    );

    let validator = generate_transformation_validator(&metadata_list);
    assert!(
        validator.len() <= transformation_validator_output_cap(&metadata_list),
        "validator length {} exceeded cap {}",
        validator.len(),
        transformation_validator_output_cap(&metadata_list)
    );

    let dynamic_contract = build_dynamic_pipeline_contract(static_contract, &metadata_list);
    assert!(
        dynamic_contract.len()
            <= dynamic_pipeline_contract_output_cap(static_contract, &metadata_list),
        "dynamic contract length {} exceeded cap {}",
        dynamic_contract.len(),
        dynamic_pipeline_contract_output_cap(static_contract, &metadata_list)
    );
}
