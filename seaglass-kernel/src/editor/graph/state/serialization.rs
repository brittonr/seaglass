use super::super::error;
use super::{CompatibilityPolicy, Edge, EditorGraph, NodeRecord};

#[derive(serde::Serialize)]
struct SerializableGraph<'a> {
    nodes: &'a alloc::collections::BTreeMap<alloc::string::String, NodeRecord>,
    edges: &'a [Edge],
    next_port_id: u64,
    port_owner:
        &'a alloc::collections::BTreeMap<crate::editor::ports::PortId, alloc::string::String>,
    #[serde(skip_serializing_if = "CompatibilityPolicy::is_default")]
    compatibility_policy: CompatibilityPolicy,
}

impl serde::Serialize for EditorGraph {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        if self.compat_fn.is_some() {
            return Err(serde::ser::Error::custom(
                "runtime compatibility callback cannot be serialized; use a durable compatibility policy",
            ));
        }
        if let Err(error) = self.validate_integrity() {
            return Err(match error {
                error::GraphError::InvalidGraph("node position must be finite") => {
                    serde::ser::Error::custom("node position must be finite")
                }
                other => serde::ser::Error::custom(other),
            });
        }
        serde::Serialize::serialize(
            &SerializableGraph {
                nodes: &self.nodes,
                edges: &self.edges,
                next_port_id: self.next_port_id,
                port_owner: &self.port_owner,
                compatibility_policy: self.compatibility_policy,
            },
            serializer,
        )
    }
}

#[derive(serde::Deserialize)]
struct GraphFields {
    #[serde(deserialize_with = "deserialize_unique_map")]
    nodes: alloc::collections::BTreeMap<alloc::string::String, NodeRecord>,
    edges: alloc::vec::Vec<Edge>,
    next_port_id: u64,
    #[serde(deserialize_with = "deserialize_unique_map")]
    port_owner: alloc::collections::BTreeMap<crate::editor::ports::PortId, alloc::string::String>,
    #[serde(default)]
    compatibility_policy: CompatibilityPolicy,
}

fn deserialize_unique_map<'de, D, K, V>(
    deserializer: D,
) -> Result<alloc::collections::BTreeMap<K, V>, D::Error>
where
    D: serde::Deserializer<'de>,
    K: Ord + serde::Deserialize<'de>,
    V: serde::Deserialize<'de>,
{
    struct UniqueMap<K, V>(core::marker::PhantomData<(K, V)>);
    impl<'de, K, V> serde::de::Visitor<'de> for UniqueMap<K, V>
    where
        K: Ord + serde::Deserialize<'de>,
        V: serde::Deserialize<'de>,
    {
        type Value = alloc::collections::BTreeMap<K, V>;

        fn expecting(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
            f.write_str("a map with unique keys")
        }

        fn visit_map<M: serde::de::MapAccess<'de>>(
            self,
            mut map: M,
        ) -> Result<Self::Value, M::Error> {
            let mut entries = alloc::collections::BTreeMap::new();
            while let Some((key, value)) = map.next_entry()? {
                if entries.insert(key, value).is_some() {
                    return Err(serde::de::Error::custom("duplicate graph map key"));
                }
            }
            Ok(entries)
        }
    }
    deserializer.deserialize_map(UniqueMap(core::marker::PhantomData))
}
impl<'de> serde::Deserialize<'de> for EditorGraph {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let fields = <GraphFields as serde::Deserialize>::deserialize(deserializer)?;
        let graph = Self {
            nodes: fields.nodes,
            edges: fields.edges,
            next_port_id: fields.next_port_id,
            port_owner: fields.port_owner,
            compatibility_policy: fields.compatibility_policy,
            compat_fn: None,
        };
        graph
            .validate_integrity()
            .map_err(serde::de::Error::custom)?;
        Ok(graph)
    }
}
