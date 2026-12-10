//! Causal edges between recorded events.
//!
//! Only *confirmed* relations are stored here: an event that names its parent,
//! two events on the same resource in sequence order, and the rename origin of
//! a path. Nothing is inferred from timestamps alone.

use crate::model::{Event, EventKind};
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Relation {
    /// Event `to` follows event `from` on the same resource.
    SameResource,
    /// Event `to` renamed or moved the path recorded by event `from`.
    RenameOrigin,
    /// Event `to` explicitly names `from` as its parent.
    Parent,
}

impl Relation {
    pub fn as_str(self) -> &'static str {
        match self {
            Relation::SameResource => "same-resource",
            Relation::RenameOrigin => "rename-origin",
            Relation::Parent => "parent",
        }
    }
}

#[derive(Debug, Clone)]
pub struct Edge {
    pub from: String,
    pub to: String,
    pub relation: Relation,
}

#[derive(Debug, Clone, Default)]
pub struct Graph {
    pub edges: Vec<Edge>,
}

impl Graph {
    pub fn build(events: &[Event]) -> Self {
        let mut graph = Graph::default();
        let mut last_on_resource: HashMap<&str, &Event> = HashMap::new();
        let mut last_on_path: HashMap<&str, &Event> = HashMap::new();

        for ev in events {
            if let Some(parent) = ev.parent.as_deref() {
                graph.edges.push(Edge {
                    from: parent.to_string(),
                    to: ev.id.clone(),
                    relation: Relation::Parent,
                });
            }
            if let Some(prev) = last_on_resource.get(ev.resource.as_str()) {
                if prev.id != ev.id {
                    graph.edges.push(Edge {
                        from: prev.id.clone(),
                        to: ev.id.clone(),
                        relation: Relation::SameResource,
                    });
                }
            }
            if matches!(ev.kind, EventKind::Renamed | EventKind::Moved) {
                if let Some(prev_path) = ev.prev_path.as_deref() {
                    if let Some(origin) = last_on_path.get(prev_path) {
                        graph.edges.push(Edge {
                            from: origin.id.clone(),
                            to: ev.id.clone(),
                            relation: Relation::RenameOrigin,
                        });
                    }
                }
            }
            last_on_resource.insert(ev.resource.as_str(), ev);
            last_on_path.insert(ev.path.as_str(), ev);
        }
        graph
    }

    pub fn children_of<'a>(&'a self, event_id: &str) -> Vec<&'a Edge> {
        self.edges.iter().filter(|e| e.from == event_id).collect()
    }

    /// Events recorded after `seq` that touch the same resource.
    pub fn later_changes<'a>(&self, events: &'a [Event], resource: &str, seq: u64) -> Vec<&'a Event> {
        events
            .iter()
            .filter(|e| e.resource == resource && e.seq > seq)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{new_event, Reversibility};

    fn ev(seq: u64, kind: EventKind, resource: &str) -> Event {
        new_event(seq, kind, resource, "C:/w/a.txt", None, Reversibility::Reversible)
    }

    #[test]
    fn chains_events_on_the_same_resource() {
        let a = ev(1, EventKind::Created, "w1:a.txt");
        let mut b = ev(2, EventKind::Modified, "w1:a.txt");
        b.parent = Some(a.id.clone());
        let g = Graph::build(&[a.clone(), b.clone()]);
        assert!(g.edges.iter().any(|e| e.relation == Relation::Parent
            && e.from == a.id
            && e.to == b.id));
        assert!(g
            .edges
            .iter()
            .any(|e| e.relation == Relation::SameResource));
    }

    #[test]
    fn no_timestamp_inference() {
        let a = ev(1, EventKind::Created, "w1:a.txt");
        let b = ev(2, EventKind::Created, "w1:b.txt");
        let g = Graph::build(&[a, b]);
        assert_eq!(g.edges.len(), 0);
    }
}
