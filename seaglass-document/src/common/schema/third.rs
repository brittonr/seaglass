#[cfg(test)]
mod tests {


    #[test]
    fn scalar_writes_reject_empty_document_keys() {
        let mut doc = automerge::AutoCommit::new();

        let err = super::put_string(&mut doc, &automerge::ROOT, "", Some("value"))
            .expect_err("empty key should fail closed");

        assert!(
            err.to_string().contains("document key must not be empty"),
            "unexpected error: {err}"
        );
    }

    #[test]
    fn object_writes_reject_empty_document_keys() {
        let mut doc = automerge::AutoCommit::new();

        let err = super::put_map(&mut doc, &automerge::ROOT, "").expect_err("empty key should fail closed");

        assert!(
            err.to_string().contains("document key must not be empty"),
            "unexpected error: {err}"
        );
    }
}
