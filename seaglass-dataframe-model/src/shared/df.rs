//! Platform-specific shared pointer type for DataFrames.
//!
//! WASM uses Rc (single-threaded), native uses Arc (multi-threaded).

use polars::prelude::DataFrame;

#[cfg(target_arch = "wasm32")]
pub type SharedDataFrame = std::rc::Rc<DataFrame>;

#[cfg(not(target_arch = "wasm32"))]
pub type SharedDataFrame = std::sync::Arc<DataFrame>;

#[cfg(target_arch = "wasm32")]
type WeakDataFrame = std::rc::Weak<DataFrame>;

#[cfg(not(target_arch = "wasm32"))]
type WeakDataFrame = std::sync::Weak<DataFrame>;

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

/// Cheap frame handle for UI props and change detection.
///
/// Equality is pointer identity: two handles are equal only when they share the
/// same allocation. UI frameworks that memoize on `PartialEq` (Dioxus props)
/// therefore never compare frame contents cell by cell, and a replaced frame
/// always compares unequal even when its contents happen to match.
/// Borrow through [`FrameHandle::shared`] for DataFrame operations.
#[derive(Debug, Clone)]
pub struct FrameHandle(SharedDataFrame);

impl FrameHandle {
    /// Borrow the underlying shared pointer for explicit DataFrame access.
    pub fn shared(&self) -> &SharedDataFrame {
        &self.0
    }

    /// Unwrap into the underlying shared pointer.
    pub fn into_shared(self) -> SharedDataFrame {
        self.0
    }
}

impl PartialEq for FrameHandle {
    fn eq(&self, other: &Self) -> bool {
        SharedDataFrame::ptr_eq(&self.0, &other.0)
    }
}

impl Eq for FrameHandle {}

impl From<SharedDataFrame> for FrameHandle {
    fn from(shared: SharedDataFrame) -> Self {
        Self(shared)
    }
}

impl From<&SharedDataFrame> for FrameHandle {
    fn from(shared: &SharedDataFrame) -> Self {
        Self(SharedDataFrame::clone(shared))
    }
}

/// Allocation identity of a shared frame that does not keep its data alive.
///
/// Holds a weak reference, so the frame's allocation cannot be reused by a
/// different frame while the identity exists (no address reuse false
/// positives). Equality is pointer identity, never content comparison.
#[derive(Debug, Clone)]
pub struct FrameIdentity(WeakDataFrame);

impl FrameIdentity {
    /// Capture the identity of a shared frame allocation.
    pub fn of(frame: &SharedDataFrame) -> Self {
        Self(SharedDataFrame::downgrade(frame))
    }

    /// Return true when `frame` is the same allocation this identity captured.
    pub fn is(&self, frame: &SharedDataFrame) -> bool {
        std::ptr::eq(self.0.as_ptr(), SharedDataFrame::as_ptr(frame))
    }
}

impl PartialEq for FrameIdentity {
    fn eq(&self, other: &Self) -> bool {
        WeakDataFrame::ptr_eq(&self.0, &other.0)
    }
}

impl Eq for FrameIdentity {}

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

    #[test]
    fn frame_handle_equality_is_allocation_identity_not_content() {
        let sample = polars::df! {
            "name" => &["Alice", "Bob"],
            "age" => &[ALICE_AGE, BOB_AGE],
        }
        .expect("sample dataframe should build");
        let first = FrameHandle::from(sample.clone().into_shared());
        let same_allocation = first.clone();
        let equal_contents = FrameHandle::from(sample.into_shared());

        assert_eq!(first, same_allocation);
        assert_ne!(first, equal_contents);
        assert_eq!(first.shared().height(), equal_contents.shared().height());
    }

    #[test]
    fn frame_identity_never_matches_a_later_frame_after_the_original_drops() {
        let original = empty_shared_dataframe();
        let identity = FrameIdentity::of(&original);
        let equal_contents = empty_shared_dataframe();

        assert!(identity.is(&original));
        assert!(!identity.is(&equal_contents));
        assert_eq!(identity, FrameIdentity::of(&original));

        drop(original);
        let replacement = empty_shared_dataframe();

        assert!(!identity.is(&replacement));
        assert_ne!(identity, FrameIdentity::of(&replacement));
    }
}
