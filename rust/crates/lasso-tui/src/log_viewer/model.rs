//! Row identity proves overlap; repeated messages and unrelated scopes do not.
use lasso_core::LogRow;
use std::collections::{HashMap, HashSet, VecDeque};
pub(crate) const LIMIT: usize = 10_000;
#[derive(Clone, PartialEq, Eq)]
pub(crate) struct Scope {
    pub epoch: u64,
    pub service: String,
    pub stream: String,
    pub search: String,
}
pub(crate) struct Row {
    pub stamp: u64,
    pub value: LogRow,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Merge {
    Replaced,
    Appended,
    Unchanged,
}
#[derive(Default)]
pub(crate) struct Segment {
    scope: Option<Scope>,
    rows: VecDeque<Row>,
    gap: bool,
    version: u64,
    next_stamp: u64,
}
pub(crate) fn same(a: &LogRow, b: &LogRow) -> bool {
    a.row_id == b.row_id
        && a.service_id == b.service_id
        && a.stream == b.stream
        && a.run_id == b.run_id
        && a.time == b.time
        && a.text == b.text
        && a.truncated == b.truncated
}
impl Segment {
    pub fn rows(&self) -> &VecDeque<Row> {
        &self.rows
    }
    pub fn gap(&self) -> bool {
        self.gap
    }
    pub fn version(&self) -> u64 {
        self.version
    }
    pub fn scope(&self) -> Option<&Scope> {
        self.scope.as_ref()
    }
    fn replace(&mut self, scope: Scope, rows: Vec<LogRow>, gap: bool) {
        self.scope = Some(scope);
        self.rows.clear();
        self.gap = gap;
        for value in rows {
            self.next_stamp += 1;
            self.rows.push_back(Row {
                stamp: self.next_stamp,
                value,
            });
        }
        self.bound();
        self.version += 1;
    }
    fn bound(&mut self) {
        while self.rows.len() > LIMIT {
            self.rows.pop_front();
        }
    }
    /// Caller supplies rows from the admitted DTO under its actual read epoch.
    /// A rejected window leaves the previous segment unchanged.
    pub fn admit(&mut self, scope: Scope, rows: Vec<LogRow>) -> Result<Merge, &'static str> {
        if rows.len() > LIMIT
            || self.version == u64::MAX
            || self.next_stamp.checked_add(rows.len() as u64).is_none()
            || !matches!(scope.stream.as_str(), "combined" | "stdout" | "stderr")
            || scope.service.is_empty()
            || scope.search.len() > 256
        {
            return Err("Log source refused");
        }
        let mut seen = HashSet::new();
        if !rows.iter().all(|r| {
            r.service_id == scope.service
                && !r.row_id.is_empty()
                && seen.insert(r.row_id.as_str())
                && r.text.len() <= 4096
                && (r.stream == scope.stream
                    || scope.stream == "combined"
                        && matches!(r.stream.as_str(), "stdout" | "stderr"))
        }) {
            return Err("Log source refused");
        }
        if self.scope.as_ref() != Some(&scope) {
            self.replace(scope, rows, false);
            return Ok(Merge::Replaced);
        }
        if rows.is_empty() {
            if self.rows.is_empty() {
                return Ok(Merge::Unchanged);
            }
            self.replace(scope, rows, true);
            return Ok(Merge::Replaced);
        }
        if self.rows.is_empty() {
            self.replace(scope, rows, self.gap);
            return Ok(Merge::Replaced);
        }
        let positions: HashMap<&str, usize> = self
            .rows
            .iter()
            .enumerate()
            .map(|(i, r)| (r.value.row_id.as_str(), i))
            .collect();
        let overlaps = rows
            .iter()
            .enumerate()
            .filter_map(|(i, r)| positions.get(r.row_id.as_str()).map(|&p| (i, p)))
            .collect::<Vec<_>>();
        let continuous = match (overlaps.first(), overlaps.last()) {
            (Some(&(first, start)), Some(&(last, end))) => {
                first == 0
                    && end + 1 == self.rows.len()
                    && last + 1 == self.rows.len() - start
                    && rows[..=last]
                        .iter()
                        .zip(self.rows.iter().skip(start))
                        .all(|(a, b)| same(a, &b.value))
                    && rows.last().expect("nonempty").run_id
                        == self.rows.back().expect("nonempty").value.run_id
            }
            _ => false,
        };
        let append_from = overlaps.last().map_or(0, |(i, _)| i + 1);
        drop(positions);
        if !continuous {
            self.replace(scope, rows, true);
            return Ok(Merge::Replaced);
        }
        if append_from == rows.len() {
            return Ok(Merge::Unchanged);
        }
        for value in rows.into_iter().skip(append_from) {
            self.next_stamp += 1;
            self.rows.push_back(Row {
                stamp: self.next_stamp,
                value,
            });
        }
        self.bound();
        self.version += 1;
        Ok(Merge::Appended)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn scope() -> Scope {
        Scope {
            epoch: 9,
            service: "demo".into(),
            stream: "combined".into(),
            search: String::new(),
        }
    }
    fn row(id: usize) -> LogRow {
        LogRow {
            row_id: format!("row{id}"),
            service_id: "demo".into(),
            stream: "stdout".into(),
            run_id: "run1".into(),
            time: "2026-12-27T00:00:00.000Z".into(),
            text: "same repeated message".into(),
            truncated: false,
        }
    }
    fn ids(segment: &Segment) -> Vec<String> {
        segment
            .rows()
            .iter()
            .map(|r| r.value.row_id.clone())
            .collect()
    }
    #[test]
    fn only_exact_contiguous_tail_overlap_appends_and_identical_window_is_no_change() {
        let mut s = Segment::default();
        assert_eq!(s.admit(scope(), vec![row(1), row(2)]), Ok(Merge::Replaced));
        let version = s.version();
        assert_eq!(s.admit(scope(), vec![row(1), row(2)]), Ok(Merge::Unchanged));
        assert_eq!(s.version(), version);
        assert_eq!(s.admit(scope(), vec![row(2), row(3)]), Ok(Merge::Appended));
        assert_eq!(ids(&s), ["row1", "row2", "row3"]);
        assert!(!s.gap());
    }
    #[test]
    fn disjoint_reordered_changed_payload_and_new_run_replace_with_gap() {
        for (mut window, kind) in [
            (vec![row(3)], 0),
            (vec![row(2), row(1)], 1),
            (vec![row(2), row(3)], 2),
            (vec![row(2), row(3)], 3),
        ] {
            let mut s = Segment::default();
            s.admit(scope(), vec![row(1), row(2)]).unwrap();
            if kind == 2 {
                window[0].text = "changed bytes with same ID".into();
            }
            if kind == 3 {
                window[1].run_id = "run2".into();
            }
            assert_eq!(s.admit(scope(), window), Ok(Merge::Replaced));
            assert!(s.gap());
        }
    }
    #[test]
    fn foreign_or_duplicate_window_never_changes_current_scope_or_rows() {
        let mut s = Segment::default();
        s.admit(scope(), vec![row(1)]).unwrap();
        let before = s.version();
        let mut foreign = row(2);
        foreign.service_id = "other".into();
        for bad in [vec![foreign], vec![row(2), row(2)]] {
            assert!(s.admit(scope(), bad).is_err());
            assert_eq!(ids(&s), ["row1"]);
            assert_eq!(s.version(), before);
        }
        let mut changed = scope();
        changed.epoch += 1;
        s.admit(changed, vec![row(3)]).unwrap();
        assert_eq!(ids(&s), ["row3"]);
        assert!(!s.gap());
    }
    #[test]
    fn retained_rows_are_bounded_and_do_not_collapse_repeated_text() {
        let mut s = Segment::default();
        s.admit(scope(), (0..LIMIT).map(row).collect()).unwrap();
        let first_stamp = s.rows()[1].stamp;
        s.admit(scope(), vec![row(LIMIT - 1), row(LIMIT)]).unwrap();
        assert_eq!(s.rows().len(), LIMIT);
        assert_eq!(s.rows()[0].value.row_id, "row1");
        assert_eq!(s.rows()[0].stamp, first_stamp);
        assert_eq!(s.rows().back().unwrap().value.row_id, "row10000");
        s.admit(scope(), vec![]).unwrap();
        assert!(s.rows().is_empty());
        assert!(s.gap());
    }
    #[test]
    fn exhausted_cache_identities_refuse_before_changing_rows() {
        let mut s = Segment::default();
        s.admit(scope(), vec![row(1)]).unwrap();
        s.next_stamp = u64::MAX;
        let before = s.version();
        assert!(s.admit(scope(), vec![row(1), row(2)]).is_err());
        assert_eq!(s.version(), before);
        assert_eq!(ids(&s), ["row1"]);
        s.version = u64::MAX;
        assert!(s.admit(scope(), vec![]).is_err());
        assert_eq!(ids(&s), ["row1"]);
    }
}
