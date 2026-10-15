pub(super) const OWNERS: &[Owner] = &[
    Owner {
        needle: "seaglass_nickel::app_config",
        target: "seaglass_config_nickel::app_config",
    },
    Owner {
        needle: "seaglass_nickel::contract_validation",
        target: "seaglass_config_nickel::contract_validation",
    },
    Owner {
        needle: "seaglass_nickel::templates",
        target: "seaglass_config_nickel::templates",
    },
    Owner {
        needle: "seaglass_nickel::evaluate_keybindings_file",
        target: "seaglass_config_nickel::evaluate_keybindings_file",
    },
    Owner {
        needle: "seaglass_nickel::evaluate_mapping_file",
        target: "seaglass_config_nickel::evaluate_mapping_file",
    },
    Owner {
        needle: "seaglass_nickel::evaluate_pipeline_str",
        target: "seaglass_config_nickel::evaluate_pipeline_str",
    },
    Owner {
        needle: "seaglass_nickel::evaluate_str",
        target: "seaglass_config_nickel::evaluate_str",
    },
    Owner {
        needle: "seaglass_nickel::evaluate_theme_str",
        target: "seaglass_config_nickel::evaluate_theme_str",
    },
    Owner {
        needle: "seaglass_nickel::evaluate_with_contract",
        target: "seaglass_config_nickel::evaluate_with_contract",
    },
    Owner {
        needle: "seaglass_nickel::set_transformation_metadata",
        target: "seaglass_config_nickel::set_transformation_metadata",
    },
    Owner {
        needle: "seaglass_nickel::to_nickel",
        target: "seaglass_nickel_eval::to_nickel",
    },
    Owner {
        needle: "seaglass_nickel::ContractSource",
        target: "seaglass_config_nickel::ContractSource",
    },
    Owner {
        needle: "seaglass_nickel::NickelError",
        target: "seaglass_nickel_eval::NickelError",
    },
];

#[derive(Debug, Clone, Copy)]
pub(super) struct Owner {
    pub(super) needle: &'static str,
    pub(super) target: &'static str,
}
