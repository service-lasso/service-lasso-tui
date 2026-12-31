//! Lab group cards, backed by admitted predicate membership and optional readings.
use super::*;
use lasso_ui::{Group, Row};
const LINE: Color = Color::Rgb(45, 67, 85);
const ACTIVE: Color = Color::Rgb(17, 39, 49);
const BRIGHT: Color = Color::Rgb(229, 244, 250);
fn text(f: &mut Frame, x: u16, y: u16, width: u16, value: &str, fg: Color, bg: Color) {
    if width > 0 {
        f.buffer_mut().set_stringn(
            x,
            y,
            safe(value),
            usize::from(width),
            Style::new().fg(fg).bg(bg),
        );
    }
}
fn spark(points: &[f64], width: usize) -> String {
    let peak = points.iter().copied().fold(0.1, f64::max);
    points
        .iter()
        .skip(points.len().saturating_sub(width))
        .map(|v| {
            ['·', '▁', '▂', '▃', '▄', '▅', '▆', '▇', '█']
                [(v / peak * 8.).round().clamp(0., 8.) as usize]
        })
        .collect()
}
fn status(row: &Row, demo: bool) -> (&'static str, Color) {
    match (row.running.as_str(), row.health_status.as_str()) {
        ("no", _) => ("○ stopped", DIM),
        (_, "healthy") => ("● healthy", GREEN),
        (_, "unhealthy") if demo => ("▲ degraded", AMBER),
        (_, "unhealthy") => ("▲ unhealthy", AMBER),
        ("yes", _) => ("● running", CYAN),
        _ => ("? unknown", DIM),
    }
}
fn member_history<'a>(
    stack: &'a Stack,
    demo: Option<&'a std::collections::HashMap<String, Vec<f64>>>,
    id: &str,
) -> Option<&'a [f64]> {
    if let Some(points) = demo {
        points.get(id).map(Vec::as_slice)
    } else {
        stack.group_history(id)
    }
}
impl App {
    pub(super) fn group_editing(&self) -> bool {
        self.group_edit.is_some()
    }
    pub(super) fn group_filtered(&self) -> bool {
        !self.group_filter.is_empty()
    }
    fn visible_groups(&self) -> Vec<(usize, Group)> {
        let query = self.group_filter.to_lowercase();
        self.stack
            .groups()
            .into_iter()
            .enumerate()
            .filter(|(_, g)| {
                query.is_empty()
                    || g.name().to_lowercase().contains(&query)
                    || format!("{} services", self.stack.members(*g).count()).contains(&query)
                    || self.stack.members(*g).any(|r| {
                        r.service_id.to_lowercase().contains(&query)
                            || r.display_name.to_lowercase().contains(&query)
                            || status(r, self.demo).0.contains(&query)
                    })
            })
            .collect()
    }
    pub(super) fn group_cards(&mut self, f: &mut Frame, r: Rect) {
        self.variable_hits.clear();
        self.group_member_hits.clear();
        let r = Rect::new(r.x + 1, r.y, r.width.saturating_sub(2), r.height);
        if r.width < 70 || r.height < 12 {
            return;
        }
        let groups = self.visible_groups();
        let count = groups.len();
        if !groups.iter().any(|(i, _)| *i == self.variable_offset) {
            self.variable_offset = groups.first().map_or(0, |(i, _)| *i);
        }
        text(
            f,
            r.x + 1,
            r.y,
            37,
            &if count == 0 {
                "Service groups · 0".into()
            } else {
                format!("Service groups · 1–{count} of {count}")
            },
            INK,
            BG,
        );
        if let Some(edit) = &self.group_edit {
            text(
                f,
                r.x + 30,
                r.y,
                r.width - 45,
                &format!("/ {edit}▏"),
                CYAN,
                BG,
            );
        } else if !self.group_filter.is_empty() {
            text(
                f,
                r.x + 38,
                r.y,
                r.width - 52,
                &format!("/ {}", self.group_filter),
                CYAN,
                BG,
            );
        } else if r.width >= 94 {
            text(
                f,
                r.x + 30,
                r.y,
                r.width - 45,
                "Click a service to inspect  ·  Enter opens the group",
                DIM,
                BG,
            );
        }
        let filter = Rect::new(r.right() - 12, r.y, 10, 1);
        text(
            f,
            filter.x,
            filter.y,
            filter.width,
            " / Filter ",
            CYAN,
            FOCUS,
        );
        if count == 0 {
            text(
                f,
                r.x + 2,
                r.y + 3,
                r.width - 4,
                "No matches · Esc clears filter",
                AMBER,
                BG,
            );
        }
        let avail = r.height - 1;
        let height = (avail / 2).min(16);
        let gap = u16::from(avail > height * 2);
        let mut actions = vec![];
        for (slot, (i, g)) in groups.into_iter().enumerate() {
            let col = slot as u16 % 2;
            let row = slot as u16 / 2;
            let left = col * (r.width + 1) / 2;
            let right = (col + 1) * (r.width + 1) / 2 - 1;
            let card = Rect::new(
                r.x + left,
                r.y + 1 + row * (height + gap),
                right - left,
                height,
            );
            if card.bottom() > r.bottom() {
                continue;
            }
            self.draw_group_card(f, card, i, g, (r.width - 1) / 2);
            actions.push((
                Rect::new(card.right() - 16, card.bottom() - 2, 14, 1),
                i + 4,
            ));
        }
        self.variable_hits.extend(actions);
        self.variable_hits.push((filter, 8));
    }
    fn draw_group_card(
        &mut self,
        f: &mut Frame,
        r: Rect,
        index: usize,
        g: Group,
        column_width: u16,
    ) {
        let active = index == self.variable_offset;
        let bg = if active { ACTIVE } else { PANEL };
        let color = match g {
            Group::Edge => Color::Rgb(110, 183, 255),
            Group::Application | Group::Running => CYAN,
            Group::Data => LAV,
            _ => AMBER,
        };
        f.render_widget(
            Block::bordered()
                .border_type(ratatui::widgets::BorderType::Rounded)
                .border_style(if active { CYAN } else { LINE })
                .bg(bg),
            r,
        );
        self.variable_hits.push((r, index));
        let demo_history = self.demo.then(crate::fixture::demo_cpu_history);
        let members: Vec<_> = self.stack.members(g).cloned().collect();
        let n = members.len();
        let ready = members
            .iter()
            .filter(|r| r.running == "yes" && r.health_status == "healthy")
            .count();
        let x = r.x + 2;
        let end = r.right() - 2;
        text(f, x, r.y, 20, &format!(" ◆ {} ", g.name()), color, bg);
        let summary = format!(" {ready}/{n} ready ");
        let summary_width = (summary.len() as u16).min(r.width - 4);
        text(
            f,
            end - summary_width,
            r.y,
            summary_width,
            &summary,
            if ready == n { GREEN } else { AMBER },
            bg,
        );
        let roomy = r.height >= 12;
        let large = column_width >= 55;
        let cpu_x = end - if large { 17 } else { 6 };
        let col = x + 12;
        let mut y = r.y + 1;
        if r.height >= 10 {
            text(f, x, y, 10, "SERVICE", DIM, bg);
            text(f, col, y, 10, "HEALTH", DIM, bg);
            text(f, cpu_x, y, 6, "   CPU", DIM, bg);
            if large {
                text(f, end - 8, y, 8, "  MEMORY", DIM, bg);
            }
            if column_width >= 67 {
                text(f, col + 12, y, 10, "PORT", DIM, bg);
            }
            y += 1;
        }
        let separator = if roomy { r.y + 7 } else { r.bottom() - 2 };
        let available = usize::from(separator.saturating_sub(y));
        let visible = n.min(available.saturating_sub(usize::from(n > available)));
        for row in members.iter().take(visible) {
            let hit = Rect::new(x - 1, y, r.width - 2, 1);
            f.buffer_mut().set_style(hit, Style::new().bg(bg));
            let (state, state_color) = status(row, self.demo);
            text(f, x, y, 11, &row.service_id, BRIGHT, bg);
            text(f, col, y, 11, state, state_color, bg);
            if column_width >= 67 {
                text(
                    f,
                    col + 12,
                    y,
                    6,
                    &self
                        .stack
                        .group_port(&row.service_id)
                        .map_or("—".into(), |p| p.to_string()),
                    DIM,
                    bg,
                );
            }
            let sx = if column_width >= 67 {
                col + 19
            } else {
                col + 11
            };
            if cpu_x > sx + 4
                && let Some(points) =
                    member_history(&self.stack, demo_history.as_ref(), &row.service_id)
            {
                text(
                    f,
                    sx,
                    y,
                    cpu_x - sx - 1,
                    &spark(points, usize::from(cpu_x - sx - 1)),
                    color,
                    bg,
                );
            }
            let usage = self.stack.group_usage(&row.service_id);
            let cpu = usage
                .and_then(|u| u.cpu)
                .filter(|v| v.is_finite() && *v >= 0.);
            let mem = usage.and_then(|u| u.mib);
            text(
                f,
                cpu_x,
                y,
                6,
                &cpu.map_or("     —".into(), |v| format!("{v:5.1}%")),
                INK,
                bg,
            );
            if large {
                text(
                    f,
                    end - 8,
                    y,
                    8,
                    &mem.map_or("       —".into(), |v| format!("{v:4} MiB")),
                    LAV,
                    bg,
                );
            }
            self.group_member_hits
                .push((hit, g, row.service_id.clone()));
            y += 1;
        }
        if visible < n {
            text(
                f,
                x,
                y,
                r.width - 4,
                &format!("+{} more · View group", n - visible),
                DIM,
                bg,
            );
        }
        let cpu = (!members.is_empty())
            .then(|| {
                members.iter().try_fold(0., |sum, row| {
                    if self.demo && row.running == "no" {
                        Some(sum)
                    } else {
                        self.stack
                            .group_usage(&row.service_id)
                            .and_then(|u| u.cpu)
                            .filter(|v| v.is_finite() && *v >= 0.)
                            .map(|v| sum + v)
                    }
                })
            })
            .flatten();
        let mem = (!members.is_empty())
            .then(|| {
                members.iter().try_fold(0u64, |sum, row| {
                    if self.demo && row.running == "no" {
                        Some(sum)
                    } else {
                        self.stack
                            .group_usage(&row.service_id)
                            .and_then(|u| u.mib)
                            .and_then(|v| sum.checked_add(v))
                    }
                })
            })
            .flatten();
        if roomy {
            text(
                f,
                x,
                separator,
                r.width - 4,
                &"─".repeat(usize::from(r.width - 4)),
                LINE,
                bg,
            );
            text(
                f,
                x + 1,
                separator,
                18,
                if self.demo {
                    " CPU · 2 min "
                } else {
                    " Observed CPU "
                },
                color,
                bg,
            );
            let histories: Option<Vec<&[f64]>> = members
                .iter()
                .map(|row| member_history(&self.stack, demo_history.as_ref(), &row.service_id))
                .collect();
            let history = histories
                .filter(|v| !v.is_empty() && v.iter().all(|s| s.len() == v[0].len()))
                .map(|v| {
                    (0..v[0].len())
                        .map(|i| v.iter().map(|s| s[i]).sum::<f64>())
                        .collect::<Vec<_>>()
                });
            if let Some(points) = history {
                let peak = points.iter().copied().fold(0., f64::max);
                if r.width - 4 >= 34 {
                    text(
                        f,
                        end - 14,
                        separator,
                        14,
                        &format!(" peak {peak:.1}% "),
                        DIM,
                        bg,
                    );
                }
                let width = usize::from(r.width - 4);
                let len = points.len();
                let values: Vec<_> = (0..width)
                    .map(|i| {
                        let lo = i * len / width;
                        let hi = ((i + 1) * len / width).max(lo + 1);
                        (points[lo..hi].iter().sum::<f64>() * 100. / (hi - lo) as f64).round()
                            as u64
                    })
                    .collect();
                f.render_widget(
                    ratatui::widgets::Sparkline::default()
                        .data(&values)
                        .max(((peak * 100.).ceil() as u64).max(1))
                        .style(Style::new().fg(color).bg(bg)),
                    Rect::new(x, separator + 1, r.width - 4, r.bottom() - 4 - separator),
                );
            } else {
                text(
                    f,
                    x,
                    separator + 1,
                    r.width - 4,
                    "Group history unreported",
                    DIM,
                    bg,
                );
            }
        }
        let total = if column_width >= 49 {
            format!(
                "{} CPU  ·  {}",
                cpu.map_or("—".into(), |v| format!("{v:.1}%")),
                mem.map_or("Memory —".into(), |v| format!("{v} MiB"))
            )
        } else {
            cpu.map_or("CPU —".into(), |v| format!("{v:.1}% CPU"))
        };
        text(f, x, r.bottom() - 2, r.width - 20, &total, color, bg);
        let label = " View group › ";
        let label_width = Line::raw(label).width() as u16;
        let at = r.right() - 2 - label_width;
        text(
            f,
            at,
            r.bottom() - 2,
            label_width,
            label,
            if active { BG } else { CYAN },
            if active { CYAN } else { bg },
        );
        if n == 0 {
            text(f, x, r.y + 2, r.width - 4, "No admitted members", DIM, bg);
        }
    }
    pub(super) fn group_input(&mut self, event: &Event, key: Option<KeyCode>) -> bool {
        if let Some(edit) = &mut self.group_edit {
            if !matches!(event,Event::Key(k) if !k.modifiers.intersects(KeyModifiers::CONTROL|KeyModifiers::ALT))
            {
                return true;
            }
            match key {
                Some(Esc) => self.group_edit = None,
                Some(Enter) => {
                    self.group_filter = self.group_edit.take().unwrap();
                    self.variable_hits.clear();
                    self.group_member_hits.clear();
                }
                Some(Backspace) => {
                    edit.pop();
                }
                Some(Char(c)) if !c.is_control() && edit.len() < 128 => edit.push(c),
                _ => {}
            }
            return true;
        }
        if key == Some(Char('/')) {
            self.group_edit = Some(self.group_filter.clone());
            return true;
        }
        if key == Some(Esc) && !self.group_filter.is_empty() {
            self.group_filter.clear();
            return true;
        }
        let groups = self.visible_groups();
        let pos = groups
            .iter()
            .position(|(i, _)| *i == self.variable_offset)
            .unwrap_or(0);
        match (event, key) {
            (Event::Mouse(m), _) if m.kind == MouseEventKind::Down(MouseButton::Left) => {
                if let Some((_, group, id)) = self
                    .group_member_hits
                    .iter()
                    .find(|(r, _, _)| r.contains((m.column, m.row).into()))
                    .cloned()
                {
                    if self.loaded && self.stack.members(group).any(|r| r.service_id == id) {
                        self.stack.select_service(&id);
                        self.navigate(Detail, true);
                    }
                    return true;
                }
                if let Some((_, i)) = self
                    .variable_hits
                    .iter()
                    .rev()
                    .find(|(r, _)| r.contains((m.column, m.row).into()))
                {
                    if *i == 8 {
                        self.group_edit = Some(self.group_filter.clone());
                    } else if (4..8).contains(i) && self.loaded {
                        let g = self.stack.groups()[*i - 4];
                        self.select_stack_tab(0);
                        self.stack.group(Some(g));
                    } else {
                        self.variable_offset = (*i).min(3);
                    }
                } else {
                    return false;
                }
            }
            (_, Some(Enter)) if self.loaded && !groups.is_empty() => {
                let g = groups[pos].1;
                self.select_stack_tab(0);
                self.stack.group(Some(g));
            }
            (_, Some(Char('v'))) if self.loaded && self.error.is_none() && !groups.is_empty() => {
                let id = self
                    .stack
                    .members(groups[pos].1)
                    .next()
                    .map(|row| row.service_id.clone());
                if let Some(id) = id {
                    self.stack.select_service(&id);
                    self.navigate(Detail, true);
                }
            }
            (_, Some(code @ (Up | Down | Left | Right | PageUp | PageDown))) => {
                let next = match code {
                    PageUp => 0,
                    PageDown => groups.len().saturating_sub(1),
                    Up => pos.saturating_sub(2),
                    Down => (pos + 2).min(groups.len().saturating_sub(1)),
                    Left => pos.saturating_sub(1),
                    _ => (pos + 1).min(groups.len().saturating_sub(1)),
                };
                if let Some((i, _)) = groups.get(next) {
                    self.variable_offset = *i;
                }
            }
            _ => return false,
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crossterm::event::MouseEvent;
    use ratatui::{Terminal, backend::TestBackend};
    #[test]
    fn group_filter_owns_hotkeys_and_searches_real_members() {
        use crossterm::event::KeyEvent;
        let mut app = App::new("fixture", true);
        app.started();
        app.receive(app.epoch, crate::fixture::load(app.query()));
        app.select_stack_tab(2);
        app.started();
        app.receive(app.epoch, crate::fixture::load(app.query()));
        let press = |app: &mut App, c| {
            assert!(!app.input(Event::Key(KeyEvent::new(c, KeyModifiers::NONE))))
        };
        press(&mut app, Char('/'));
        for c in "qG1?S".chars() {
            press(&mut app, Char(c));
        }
        assert_eq!(app.view, List);
        assert_eq!(app.stack_tab, 2);
        assert!(app.group_editing());
        assert!(!app.input(Event::Key(KeyEvent::new(Char('q'), KeyModifiers::CONTROL))));
        assert_eq!(app.group_edit.as_deref(), Some("qG1?S"));
        press(&mut app, Esc);
        assert!(!app.group_filtered());
        press(&mut app, Char('/'));
        for c in "api".chars() {
            press(&mut app, Char(c));
        }
        press(&mut app, Enter);
        assert!(app.group_filtered());
        assert_eq!(
            app.visible_groups()
                .iter()
                .map(|(_, g)| *g)
                .collect::<Vec<_>>(),
            [Group::Application]
        );
        press(&mut app, Esc);
        assert!(!app.group_filtered());
        assert_eq!(app.stack_tab, 2);
    }
    #[test]
    fn stopped_service_with_last_healthy_observation_is_not_ready() {
        let mut app = App::new("Core", false);
        app.stack.loaded(
            vec![Row {
                service_id: "db".into(),
                running: "no".into(),
                health_status: "healthy".into(),
                ..Default::default()
            }],
            "t1",
        );
        let mut term = Terminal::new(TestBackend::new(128, 39)).unwrap();
        term.draw(|f| app.group_cards(f, Rect::new(1, 3, 126, 34)))
            .unwrap();
        let text: String = term
            .backend()
            .buffer()
            .content()
            .iter()
            .map(|c| c.symbol())
            .collect();
        assert!(text.contains("○ stopped"));
        assert!(text.contains("0/1 ready") && !text.contains("1/1 ready"));
    }
    #[test]
    fn large_live_groups_bound_cards_and_click_exact_admitted_member() {
        for (width, height) in [(80, 24), (128, 39), (240, 54)] {
            let mut app = App::new("Core", false);
            app.loaded = true;
            app.stack_tab = 2;
            app.stack.loaded(
                (0..1000)
                    .map(|i| Row {
                        service_id: format!("service-{i}"),
                        running: "yes".into(),
                        ..Default::default()
                    })
                    .collect(),
                "t1",
            );
            let area = Rect::new(1, 3, width - 2, height - 5);
            let mut term = Terminal::new(TestBackend::new(width, height)).unwrap();
            term.draw(|f| app.group_cards(f, area)).unwrap();
            let text: String = term
                .backend()
                .buffer()
                .content()
                .iter()
                .map(|c| c.symbol())
                .collect();
            assert!(text.contains("more · View group"));
            assert!(text.contains("CPU —") || text.contains("— CPU"));
            assert!(!text.contains("0.0% CPU"));
            assert!(app.group_member_hits.iter().all(|(r, _, _)| r.x >= area.x
                && r.right() <= area.right()
                && r.y >= area.y
                && r.bottom() <= area.bottom()));
            let (hit, _, id) = app.group_member_hits[0].clone();
            app.group_input(
                &Event::Mouse(MouseEvent {
                    kind: MouseEventKind::Down(MouseButton::Left),
                    column: hit.x,
                    row: hit.y,
                    modifiers: KeyModifiers::NONE,
                }),
                None,
            );
            assert_eq!(app.view, Detail);
            assert_eq!(app.anchor, id);
            app.view = List;
            app.loaded = true;
            app.stack.failed("denied", false);
            app.group_input(
                &Event::Mouse(MouseEvent {
                    kind: MouseEventKind::Down(MouseButton::Left),
                    column: hit.x,
                    row: hit.y,
                    modifiers: KeyModifiers::NONE,
                }),
                None,
            );
            assert_eq!(app.view, List);
        }
    }
}
