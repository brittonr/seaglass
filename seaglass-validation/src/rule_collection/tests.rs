#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    struct TestCollectionParams<'a> {
        id: &'a str,
        name: &'a str,
        now: chrono::DateTime<chrono::Utc>,
    }

    fn test_collection(params: TestCollectionParams<'_>) -> RuleCollection {
        RuleCollection {
            id: params.id.to_string(),
            name: params.name.to_string(),
            description: Some("Shared tag search".to_string()),
            tags: vec!["team".to_string()],
            rules: Vec::new(),
            created_at: params.now,
            updated_at: params.now,
            created_by: None,
            visibility: CollectionVisibility::Private,
            share_url: None,
            rule_order: Vec::new(),
            subcollections: Vec::new(),
            version: "1.0.0".to_string(),
            checksum: None,
            contributors: Vec::new(),
        }
    }

    // Seeds `library.collections` directly: `create_collection_at` rejects duplicate
    // names, so it cannot build the tie this test orders.
    #[test]
    fn collection_queries_break_name_ties_with_id() {
        let now = chrono::Utc.with_ymd_and_hms(2025, 6, 7, 8, 9, 10).unwrap();
        let mut service = RuleCollectionService::new_at(now);
        service.library.collections.insert(
            "collection-2".to_string(),
            test_collection(TestCollectionParams {
                id: "collection-2",
                name: "Alpha Rules",
                now,
            }),
        );
        service.library.collections.insert(
            "collection-1".to_string(),
            test_collection(TestCollectionParams {
                id: "collection-1",
                name: "Alpha Rules",
                now,
            }),
        );
        service.library.collections.insert(
            "collection-3".to_string(),
            test_collection(TestCollectionParams {
                id: "collection-3",
                name: "Beta Rules",
                now,
            }),
        );

        let list_ids: Vec<_> = service
            .get_collections()
            .into_iter()
            .map(|collection| collection.id.as_str())
            .collect();
        let search_ids: Vec<_> = service
            .search_collections("shared")
            .into_iter()
            .map(|collection| collection.id.as_str())
            .collect();
        let filter_ids: Vec<_> = service
            .filter_by_tags(vec!["team".to_string()])
            .into_iter()
            .map(|collection| collection.id.as_str())
            .collect();

        assert_eq!(
            list_ids,
            vec!["collection-1", "collection-2", "collection-3"]
        );
        assert_eq!(search_ids, list_ids);
        assert_eq!(filter_ids, list_ids);
    }
}
