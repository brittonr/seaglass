#![cfg_attr(
    any(dylint, dylint_lib = "tigerstyle"),
    feature(register_tool),
    register_tool(tigerstyle)
)]
#![forbid(unsafe_code)]

//! Seaglass Nickel evaluation using Radicle's bounded Context setup.
//! JSON export happens inside Nickel to retain exact integer values.

pub mod evaluator;
mod sourcemap;
mod render;
mod wrapper;

pub use evaluator::{
    ContractFile, ContractFileWithPaths, ContractSource, ContractSourceAtPath, ContractSourceWithPaths,
    evaluate_file, evaluate_file_with_contract, evaluate_file_with_contract_and_paths,
    evaluate_file_with_paths, evaluate_source_at_path, evaluate_source_with_contract_at_path,
    evaluate_str, evaluate_str_with_paths, evaluate_to_json, evaluate_to_json_str,
    evaluate_with_contract, evaluate_with_contract_and_paths,
};
pub use radicle_nickel_eval::{
    NickelDiagnostic, NickelDiagnosticContext, NickelError, NickelErrorCategory, SourceLocation,
    errors, nickel_utils, serialize, to_nickel,
};
