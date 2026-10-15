//! Type-safe input source representation for pipeline nodes.
//!
//! Pure durable input-source logic now lives in `seaglass-kernel`.
//! This module re-exports that kernel type so existing shell callers keep the
//! same API surface while runtime wrappers stay in `seaglass-types`.

extern crate seaglass_kernel;

pub use seaglass_kernel::pipeline::input::InputSource;

#[cfg(test)]
mod tests {
    use super::InputSource;

    #[test]
    fn parse_roundtrip_node() {
        let src = InputSource::from_string("node_1");
        assert_eq!(src, InputSource::Node("node_1".to_string()));
        assert_eq!(src.display_string(), "node_1");
    }

    #[test]
    fn parse_roundtrip_node_unmatched() {
        let src = InputSource::from_string("node_3:unmatched");
        assert_eq!(src, InputSource::NodeUnmatched("node_3".to_string()));
        assert_eq!(src.display_string(), "node_3:unmatched");
    }

    #[test]
    fn parse_original_and_file() {
        assert_eq!(InputSource::from_string("original"), InputSource::Original);
        assert_eq!(InputSource::from_string("file"), InputSource::File);
    }

    #[test]
    fn get_node_id_both_variants() {
        let node = InputSource::Node("node_1".to_string());
        let unmatched = InputSource::NodeUnmatched("node_2".to_string());
        assert_eq!(node.get_node_id(), Some("node_1"));
        assert_eq!(unmatched.get_node_id(), Some("node_2"));
        assert_eq!(InputSource::Original.get_node_id(), None);
    }

    #[test]
    fn is_node_both_variants() {
        assert!(InputSource::Node("n".into()).is_node());
        assert!(InputSource::NodeUnmatched("n".into()).is_node());
        assert!(!InputSource::Original.is_node());
        assert!(!InputSource::File.is_node());
    }

    #[test]
    fn is_unmatched() {
        assert!(InputSource::NodeUnmatched("n".into()).is_unmatched());
        assert!(!InputSource::Node("n".into()).is_unmatched());
        assert!(!InputSource::Original.is_unmatched());
    }

    #[test]
    fn is_valid_node_ref_both_variants() {
        assert!(InputSource::Node("node_1".into()).is_valid_node_ref());
        assert!(InputSource::NodeUnmatched("node_2".into()).is_valid_node_ref());
        assert!(!InputSource::Node("bad_id".into()).is_valid_node_ref());
        assert!(!InputSource::NodeUnmatched("bad_id".into()).is_valid_node_ref());
    }

    #[test]
    fn serde_roundtrip() {
        let cases = vec![
            InputSource::Original,
            InputSource::File,
            InputSource::Node("node_5".to_string()),
            InputSource::NodeUnmatched("node_7".to_string()),
        ];
        for src in cases {
            let json = serde_json::to_string(&src).unwrap();
            let parsed: InputSource = serde_json::from_str(&json).unwrap();
            assert_eq!(src, parsed, "roundtrip failed for {:?}", src);
        }
    }

    #[test]
    fn from_string_and_str_impls() {
        let from_string = InputSource::from_string("node_1:unmatched");
        let from_str = InputSource::from_string("node_1:unmatched");
        assert_eq!(
            from_string,
            InputSource::NodeUnmatched("node_1".to_string())
        );
        assert_eq!(from_str, InputSource::NodeUnmatched("node_1".to_string()));
    }

    #[test]
    fn display_impl() {
        assert_eq!(format!("{}", InputSource::Original), "original");
        assert_eq!(format!("{}", InputSource::Node("node_1".into())), "node_1");
        assert_eq!(
            format!("{}", InputSource::NodeUnmatched("node_1".into())),
            "node_1:unmatched"
        );
    }
}
