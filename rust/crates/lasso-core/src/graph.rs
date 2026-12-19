use super::{
    Availability, Client, Error, MAX_PAGES,
    wire::{self, object, rows, service_id},
};
use serde::Deserialize;
use std::collections::HashSet;

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Node {
    pub service_id: String,
    pub role: String,
    pub presence: String,
    #[serde(deserialize_with = "object")]
    pub availability: Availability,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Edge {
    pub from_service_id: String,
    pub to_service_id: String,
    pub kind: String,
    pub state: String,
}

impl Edge {
    pub(super) fn valid_for(&self, target: &str) -> bool {
        self.to_service_id == target
            && service_id(&self.from_service_id)
            && matches!(self.kind.as_str(), "service" | "provider")
            && matches!(self.state.as_str(), "satisfied" | "blocked" | "unknown")
    }
    fn key(&self) -> (&str, &str) {
        (&self.from_service_id, &self.kind)
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Fragment {
    #[serde(deserialize_with = "object")]
    node: Node,
    #[serde(deserialize_with = "rows")]
    edges: Vec<Edge>,
    edge_offset: usize,
    edge_total: usize,
    complete: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Graph {
    pub nodes: Vec<Node>,
    pub edges: Vec<Edge>,
}

#[derive(Default)]
struct Assembly {
    graph: Graph,
    ids: HashSet<String>,
    // Next incoming edge offset and declared total for an unfinished node.
    pending: Option<(usize, usize)>,
}
impl Assembly {
    fn append(&mut self, part: Fragment) -> Result<(), Error> {
        let node = part.node;
        let target = &node.service_id;
        if !service_id(target)
            || !matches!(node.role.as_str(), "service" | "provider" | "unknown")
            || !(node.presence == "present"
                || node.presence == "missing"
                    && node.role == "unknown"
                    && node.availability.reason_code.as_deref() == Some("dependency_blocked"))
            || part.edge_total > 4096
            || part.edge_offset > part.edge_total
            || part.edges.len() > 16
            || part.edges.is_empty() && part.edge_total != 0
        {
            return Err(Error::InvalidResponse);
        }
        let end = part.edge_offset + part.edges.len();
        if end > part.edge_total || part.complete != (end == part.edge_total) {
            return Err(Error::InvalidResponse);
        }
        let continuing = self.pending.is_some();
        if continuing {
            if self.pending != Some((part.edge_offset, part.edge_total))
                || self.graph.nodes.last() != Some(&node)
            {
                return Err(Error::Incomplete);
            }
        } else if part.edge_offset != 0 || !self.ids.insert(target.clone()) {
            return Err(Error::Incomplete);
        }
        let mut previous = if continuing {
            self.graph.edges.last()
        } else {
            None
        };
        for edge in &part.edges {
            if !edge.valid_for(target) || previous.is_some_and(|prev| prev.key() >= edge.key()) {
                return Err(Error::InvalidResponse);
            }
            previous = Some(edge);
        }
        if !continuing {
            self.graph.nodes.push(node);
        }
        self.graph.edges.extend(part.edges);
        self.pending = (!part.complete).then_some((end, part.edge_total));
        Ok(())
    }
}

impl Client {
    /// Return only a complete graph. Edges point from dependency to consumer.
    pub fn graph(&self) -> Result<Graph, Error> {
        self.bounded(async {
            let mut assembly = Assembly::default();
            let mut binding = None;
            let mut cursors = HashSet::new();
            let mut cursor = None;
            for _ in 0..MAX_PAGES {
                let mut request = self.get("/graph").query(&[("limit", "10")]);
                if let Some(ref c) = cursor {
                    request = request.query(&[("cursor", c)]);
                }
                let page = wire::page::<Fragment>(&self.fetch(request).await?)?;
                let identity = (page.snapshot_id, page.source_revision, page.expires_at);
                if page.truncated
                    || page.rows.len() > 10
                    || binding.get_or_insert_with(|| identity.clone()) != &identity
                {
                    return Err(Error::Incomplete);
                }
                for part in page.rows {
                    assembly.append(part)?;
                }
                let Some(next) = page.next_cursor else {
                    if assembly.pending.is_some()
                        || assembly
                            .graph
                            .edges
                            .iter()
                            .any(|e| !assembly.ids.contains(&e.from_service_id))
                    {
                        return Err(Error::Incomplete);
                    }
                    return Ok(assembly.graph);
                };
                if !cursors.insert(next.clone()) {
                    return Err(Error::Incomplete);
                }
                cursor = Some(next);
            }
            Err(Error::Incomplete)
        })
    }
}
