//! Platform-specific shared pointer type for DataFrames.
//!
//! WASM uses Rc (single-threaded), native uses Arc (multi-threaded).

use polars::prelude::DataFrame;

#[cfg(target_arch = "wasm32")]
pub type SharedDataFrame = std::rc::Rc<DataFrame>;

#[cfg(not(target_arch = "wasm32"))]
pub type SharedDataFrame = std::sync::Arc<DataFrame>;

/// Convert a DataFrame into the platform-appropriate shared pointer.
pub trait IntoSharedDataFrame {
    fn into_shared(self) -> SharedDataFrame;
}

impl IntoSharedDataFrame for DataFrame {
    fn into_shared(self) -> SharedDataFrame {
        #[cfg(target_arch = "wasm32")]
        {
            std::rc::Rc::new(self)
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            std::sync::Arc::new(self)
        }
    }
}

/// Create an empty shared DataFrame through the dataframe owner.
pub fn empty_shared_dataframe() -> SharedDataFrame {
    DataFrame::empty().into_shared()
}

/// Functional core: collect column names from a shared DataFrame owner wrapper.
pub fn get_available_columns(df: &SharedDataFrame) -> Vec<String> {
    df.get_column_names()
        .into_iter()
        .map(std::string::ToString::to_string)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALICE_AGE: i32 = 30;
    const BOB_AGE: i32 = 40;

    #[test]
    fn get_available_columns_returns_shared_dataframe_names() {
        let df = polars::df! {
            "name" => &["Alice", "Bob"],
            "age" => &[ALICE_AGE, BOB_AGE],
        }
        .expect("sample dataframe should build")
        .into_shared();

        assert_eq!(get_available_columns(&df), vec!["name", "age"]);
    }

    #[test]
    fn empty_shared_dataframe_has_no_rows_or_columns() {
        let dataframe = empty_shared_dataframe();

        assert_eq!(dataframe.height(), 0);
        assert_eq!(dataframe.width(), 0);
    }

    #[test]
    fn get_available_columns_returns_empty_for_empty_dataframe() {
        let df = empty_shared_dataframe();

        assert!(get_available_columns(&df).is_empty());
    }
}
