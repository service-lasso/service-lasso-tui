//! Lab monitor geometry. Fixture-only mount/readiness details never enter live views.
use super::*;
const DISKS: [(&str, u64, u64); 5] = [
    ("/data/postgres", 68, 80),
    ("/data/mongo", 46, 50),
    ("/var/log", 32, 20),
    ("/opt/lasso", 52, 32),
    ("/backups", 81, 100),
];
impl Dashboard {
    fn monitor_ids(&self) -> Vec<usize> {
        self.data
            .rows
            .iter()
            .enumerate()
            .filter(|(_, r)| {
                (self.overview.section != 7 || r.running == "no" || r.health_status == "unhealthy")
                    && (self.monitor_filter.is_empty()
                        || r.service_id
                            .to_lowercase()
                            .contains(&self.monitor_filter.to_lowercase())
                        || r.display_name
                            .to_lowercase()
                            .contains(&self.monitor_filter.to_lowercase()))
            })
            .map(|(i, _)| i)
            .collect()
    }
    fn monitor_disk_ids(&self) -> Vec<usize> {
        let res = self.data.resources.as_ref().unwrap();
        let q = self.monitor_filter.to_lowercase();
        if res.demo {
            (0..DISKS.len())
                .filter(|i| DISKS[*i].0.contains(&q))
                .collect()
        } else {
            (0..res.disks.len())
                .filter(|i| res.disks[*i].0.to_lowercase().contains(&q))
                .collect()
        }
    }
    pub(super) fn monitor_input(&mut self, event: &Event) -> bool {
        if !matches!(self.overview.section, 3 | 5 | 7) {
            return false;
        }
        if let Some(edit) = &mut self.monitor_edit {
            if !matches!(event, Event::Key(_)) {
                return true;
            }
            match key(event) {
                Some(KeyCode::Esc) => self.monitor_edit = None,
                Some(KeyCode::Enter) => {
                    self.monitor_filter = self.monitor_edit.take().unwrap();
                    self.overview.device = 0;
                    self.hits.clear();
                }
                Some(KeyCode::Backspace) => {
                    edit.pop();
                }
                Some(KeyCode::Char(c)) if !c.is_control() && edit.len() < 128 => edit.push(c),
                _ => {}
            }
            return true;
        }
        let mut cmd = key(event);
        if let Event::Mouse(m) = event {
            if matches!(
                m.kind,
                MouseEventKind::ScrollUp | MouseEventKind::ScrollDown
            ) && self.list.contains((m.column, m.row).into())
            {
                cmd = Some(if m.kind == MouseEventKind::ScrollUp {
                    KeyCode::Up
                } else {
                    KeyCode::Down
                });
            } else {
                match pointer(event, &self.hits) {
                    Some(Hit::Device(i)) => {
                        self.overview.device = i;
                        return true;
                    }
                    Some(Hit::Row(i)) => {
                        self.cursor = i;
                        return true;
                    }
                    Some(Hit::Open) => cmd = Some(KeyCode::Enter),
                    Some(Hit::IncidentHistory) => cmd = Some(KeyCode::Char('i')),
                    Some(Hit::MonitorFilter) => cmd = Some(KeyCode::Char('/')),
                    _ => return false,
                }
            }
        }
        let page = self.overview.section;
        let Some(k) = cmd else { return false };
        if k == KeyCode::Char('/') {
            self.monitor_edit = Some(self.monitor_filter.clone());
            return true;
        }
        if k == KeyCode::Esc && !self.monitor_filter.is_empty() {
            self.monitor_filter.clear();
            self.overview.device = 0;
            self.hits.clear();
            return true;
        }
        if k == KeyCode::Char('i') && matches!(page, 5 | 7) {
            self.incident_history = !self.incident_history;
            self.incidents = self.incident_history && !self.events().is_empty();
            self.hits.clear();
            return true;
        }
        if self.incident_history {
            return false;
        }
        if k == KeyCode::Enter {
            self.navigation = if page == 3 {
                Some(("storage", None))
            } else if page == 7 && self.monitor_ids().is_empty() && self.monitor_filter.is_empty() {
                Some(("checks", None))
            } else {
                self.selected().map(|id| ("health", Some(id.to_owned())))
            };
            return true;
        }
        if matches!(
            k,
            KeyCode::Up
                | KeyCode::Down
                | KeyCode::PageUp
                | KeyCode::PageDown
                | KeyCode::Home
                | KeyCode::End
                | KeyCode::Char('j' | 'k')
        ) {
            if page == 3 {
                self.overview.device = moved(
                    self.overview.device,
                    k,
                    self.monitor_disk_ids().len(),
                    self.capacity,
                );
            } else {
                let ids = self.monitor_ids();
                let pos = ids.iter().position(|i| *i == self.cursor).unwrap_or(0);
                if let Some(i) = ids.get(moved(pos, k, ids.len(), self.capacity)) {
                    self.cursor = *i;
                }
            }
            self.hits.clear();
            return true;
        }
        false
    }
    pub(super) fn monitor_selected(&self) -> Option<&str> {
        let ids = self.monitor_ids();
        ids.get(ids.iter().position(|i| *i == self.cursor).unwrap_or(0))
            .and_then(|i| self.data.rows.get(*i))
            .map(|r| r.service_id.as_str())
    }
    pub(super) fn draw_monitor(&mut self, f: &mut Frame, r: Rect) {
        let page = self.overview.section;
        let disk = page == 3;
        let demo = self.data.resources.as_ref().is_some_and(|r| r.demo);
        let title = match page {
            3 => "Disk",
            5 => "Service health",
            _ => "Alerts",
        };
        panel(f, r, title, CYAN, false);
        self.list = r;
        let x = r.x + 2;
        let y = r.y + 1;
        let w = r.width - 4;
        let ids = self.monitor_ids();
        let disk_ids = self.monitor_disk_ids();
        let n = if disk { disk_ids.len() } else { ids.len() };
        self.capacity = usize::from((r.height - 4) / if disk { 3 } else { 1 }).max(1);
        if self.editing() || self.filtered() {
            let prompt = if let Some(edit) = &self.monitor_edit {
                format!(" / {edit}▏ ")
            } else if self.monitor_filter.is_empty() {
                " / Filter ".into()
            } else {
                format!(" / {} × ", self.monitor_filter)
            };
            let width = (Line::raw(&prompt).width() as u16).min(r.width.saturating_sub(25));
            let filter = Rect::new(r.right() - width - 2, r.y, width, 1);
            line(f, filter.x, filter.y, filter.width, &prompt, CYAN);
            self.hits.push((filter, Hit::MonitorFilter));
        }
        if n == 0 {
            if !self.monitor_filter.is_empty() {
                line(f, x, y, w, "No matching rows · Esc clears filter", DIM);
            } else if page == 7 {
                let hit = button(
                    f,
                    x,
                    y,
                    if demo {
                        "All checks passed  ·  View checks ↗"
                    } else {
                        "No reported alerts · View checks ↗"
                    },
                    false,
                );
                self.hits.push((hit, Hit::Open));
            } else {
                line(
                    f,
                    x,
                    y,
                    w,
                    if disk {
                        "No mount or device measurements reported"
                    } else {
                        "No services reported"
                    },
                    DIM,
                );
            }
            return;
        }
        let pos = if disk {
            self.overview.device.min(n - 1)
        } else {
            ids.iter().position(|i| *i == self.cursor).unwrap_or(0)
        };
        if !disk {
            self.cursor = ids[pos];
        } else {
            self.overview.device = pos;
        }
        let start = (pos + 1).saturating_sub(self.capacity);
        line(
            f,
            x,
            y,
            w,
            if disk {
                "Mount             Capacity     Used               Disk utilisation"
            } else if !demo {
                "Service       Port    State        Core health observation"
            } else {
                "Service       Port    State        Readiness check  ·  2s interval"
            },
            DIM,
        );

        for (j, i) in (start..n).take(self.capacity).enumerate() {
            let yy = y + 1 + j as u16 * if disk { 3 } else { 1 };
            let hit = Rect::new(x, yy, w, if disk { 3 } else { 1 });
            if i == pos {
                f.buffer_mut().set_style(hit, Style::new().bg(FOCUS));
            }
            if disk {
                self.hits.push((hit, Hit::Device(i)));
                if demo {
                    let index = disk_ids[i];
                    let (name, pct, cap) = DISKS[index];
                    line(
                        f,
                        x,
                        yy,
                        w,
                        &format!("{name:<18}{cap:>3} GiB      {pct}%"),
                        INK,
                    );
                    let width = w - 39;
                    let fill = ((u64::from(width) * pct + 50) / 100) as u16;
                    line(f, x + 37, yy, width, &"━".repeat(usize::from(width)), LINE);
                    line(
                        f,
                        x + 37,
                        yy,
                        fill,
                        &"━".repeat(usize::from(fill)),
                        if pct > 75 { AMBER } else { CYAN },
                    );
                    line(
                        f,
                        x + 2,
                        yy + 1,
                        w - 2,
                        &format!(
                            "ext4    ↓ {} MiB/s read     ↑ {} MiB/s write",
                            3 + (index * 7) % 13,
                            1 + index % 8
                        ),
                        DIM,
                    );
                } else {
                    let (name, rates) = &self.data.resources.as_ref().unwrap().disks[disk_ids[i]];
                    line(f, x, yy, 18, name, INK);
                    line(
                        f,
                        x + 18,
                        yy,
                        w - 18,
                        "Capacity / utilisation unreported",
                        DIM,
                    );
                    line(
                        f,
                        x + 2,
                        yy + 1,
                        w - 2,
                        &rates.map_or_else(
                            || "Awaiting consecutive device samples".into(),
                            |(read, write)| {
                                format!("↓ {read:.2} MiB/s read     ↑ {write:.2} MiB/s write")
                            },
                        ),
                        DIM,
                    );
                }
            } else {
                let index = ids[i];
                let row = &self.data.rows[index];
                self.hits.push((hit, Hit::Row(index)));
                let port = self
                    .data
                    .resources
                    .as_ref()
                    .unwrap()
                    .rows
                    .get(&row.service_id)
                    .and_then(|c| c.port)
                    .map_or("—".into(), |p| p.to_string());
                line(
                    f,
                    x,
                    yy,
                    22,
                    &format!("{:<14}{:<8}", row.service_id, port),
                    INK,
                );
                let (status, color) = match (row.running.as_str(), row.health_status.as_str()) {
                    ("no", _) => ("○ stopped", DIM),
                    (_, "healthy") => ("● healthy", GREEN),
                    (_, "unhealthy") if demo => ("▲ degraded", AMBER),
                    (_, "unhealthy") => ("▲ unhealthy", AMBER),
                    ("yes", _) => ("● running", CYAN),
                    _ => ("○ unknown", DIM),
                };
                line(f, x + 22, yy, 13, status, color);
                let detail = if demo {
                    match row.health_status.as_str() {
                        "healthy" => "Readiness check passed",
                        "unhealthy" => "Latency 86 ms exceeds 50 ms threshold",
                        _ => "Readiness check suspended",
                    }
                } else {
                    match row.health_status.as_str() {
                        "healthy" => "Health reported healthy",
                        "unhealthy" => "Health reported unhealthy",
                        _ => "Readiness check unreported",
                    }
                };
                let observed = self
                    .data
                    .checks
                    .iter()
                    .find(|c| c.service_id == row.service_id);
                if !demo && let Some(check) = observed {
                    line(
                        f,
                        x + 35,
                        yy,
                        w - 35,
                        &format!(
                            "HTTP {} · {} ms · {}s ago",
                            if check.last_passed {
                                "passed"
                            } else {
                                "failed"
                            },
                            check.last_ms,
                            check.age_seconds
                        ),
                        if check.last_passed { GREEN } else { AMBER },
                    );
                } else {
                    line(f, x + 35, yy, w - 35, detail, color);
                }
            }
        }
        let hit = button(
            f,
            x,
            r.bottom() - 2,
            if disk {
                "[Enter] Storage ↗"
            } else {
                "[Enter] Health history ↗"
            },
            false,
        );
        self.hits.push((hit, Hit::Open));
        if !demo && !disk {
            let hit = button(f, x + 28, r.bottom() - 2, "[i] Incidents", false);
            self.hits.push((hit, Hit::IncidentHistory));
        }
    }
}
