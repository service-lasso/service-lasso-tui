//! Counts are retained only for exact row stamps; drawing need not rescan history.
use super::{
    matching::{Query, display_text},
    model::Segment,
};
use std::collections::{HashMap, HashSet};
#[derive(Default)]
pub(crate) struct Cache {
    segment: Segment,
    query: String,
    counts: HashMap<u64, u32>,
    version: Option<u64>,
    total: u64,
    matched_rows: usize,
}
impl Cache {
    pub fn segment(&self) -> &Segment {
        &self.segment
    }
    pub fn admit(
        &mut self,
        scope: super::model::Scope,
        rows: Vec<lasso_core::LogRow>,
    ) -> Result<super::model::Merge, &'static str> {
        self.segment.admit(scope, rows)
    }
    pub fn update(&mut self, query: &str) -> Result<(), &'static str> {
        if query.len() > 256 {
            return Err("Local query is too long");
        }
        let segment = &self.segment;
        let changed = query != self.query;
        if !changed && self.version == Some(segment.version()) {
            return Ok(());
        }
        if changed {
            self.counts.clear();
            self.query = query.to_owned();
        }
        let wanted = Query::new(&display_text(query));
        let retained: HashSet<_> = segment.rows().iter().map(|row| row.stamp).collect();
        self.counts.retain(|stamp, _| retained.contains(stamp));
        for row in segment.rows() {
            self.counts
                .entry(row.stamp)
                .or_insert_with(|| wanted.count(&display_text(&row.value.text)));
        }
        self.total = self.counts.values().map(|count| u64::from(*count)).sum();
        self.matched_rows = self.counts.values().filter(|&&count| count > 0).count();
        self.version = Some(segment.version());
        Ok(())
    }
    pub fn matched_rows(&self) -> usize {
        self.matched_rows
    }
    pub fn total(&self) -> u64 {
        self.total
    }
    pub fn count(&self, stamp: u64) -> u32 {
        self.counts.get(&stamp).copied().unwrap_or(0)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::log_viewer::model::Scope;
    use lasso_core::LogRow;
    fn scope(epoch: u64) -> Scope {
        Scope {
            epoch,
            service: "demo".into(),
            stream: "combined".into(),
            search: String::new(),
        }
    }
    fn row(id: &str, text: &str) -> LogRow {
        serde_json::from_value(serde_json::json!({"rowId":id,"serviceId":"demo","stream":"stdout","runId":"run1","time":"2026-12-27T00:00:00.000Z","text":text,"truncated":false})).unwrap()
    }
    #[test]
    fn cache_is_query_and_exact_row_identity_bound() {
        let mut cache = Cache::default();
        cache
            .admit(scope(1), vec![row("a", "WARNWARN"), row("b", "ok")])
            .unwrap();
        cache.update("warn").unwrap();
        assert_eq!(cache.total(), 2);
        assert_eq!(cache.matched_rows(), 1);
        let stamp = cache.segment().rows()[0].stamp;
        assert_eq!(cache.count(stamp), 2);
        cache
            .admit(scope(1), vec![row("b", "ok"), row("c", "WARN")])
            .unwrap();
        cache.update("warn").unwrap();
        assert_eq!(cache.total(), 3);
        assert_eq!(cache.matched_rows(), 2);
        cache.admit(scope(2), vec![row("a", "other")]).unwrap();
        cache.update("warn").unwrap();
        assert_eq!(cache.total(), 0);
        assert_eq!(cache.count(stamp), 0);
        cache.update("ot").unwrap();
        assert_eq!(cache.total(), 1);
        assert!(cache.update(&"a".repeat(257)).is_err());
        assert_eq!(cache.total(), 1);
    }
    #[test]
    fn local_query_uses_the_same_visible_escape_projection_as_rows() {
        let mut cache = Cache::default();
        cache
            .admit(
                scope(1),
                vec![row("a", "prefix\u{2028}WARN"), row("b", "plain")],
            )
            .unwrap();
        cache.update("\u{2028}").unwrap();
        assert_eq!(cache.total(), 1);
        cache.update("\\u2028").unwrap();
        assert_eq!(cache.total(), 1);
    }
}
