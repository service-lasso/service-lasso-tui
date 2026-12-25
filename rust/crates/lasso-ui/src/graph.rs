use super::*;
use ratatui::widgets::Paragraph;
#[path = "topology.rs"]
mod topology;
use std::collections::{HashMap, VecDeque};

type Adjacency = Vec<Vec<(usize, usize)>>;

// Kosaraju with explicit stacks so a deep declaration chain cannot exhaust
// the terminal thread's stack. Count cyclic nodes, not paths through them.
fn cyclic(out: &Adjacency, incoming: &Adjacency) -> Vec<bool> {
    let mut seen = vec![false; out.len()];
    let mut order = Vec::with_capacity(out.len());
    for root in 0..out.len() {
        if seen[root] {
            continue;
        }
        let mut stack = vec![(root, 0)];
        seen[root] = true;
        while let Some((i, next)) = stack.pop() {
            if let Some(&(j, _)) = out[i].get(next) {
                stack.push((i, next + 1));
                if !seen[j] {
                    seen[j] = true;
                    stack.push((j, 0));
                }
            } else {
                order.push(i)
            }
        }
    }
    seen.fill(false);
    let mut cycles = vec![false; out.len()];
    for i in order.into_iter().rev() {
        if seen[i] {
            continue;
        }
        let mut group = vec![i];
        seen[i] = true;
        let mut pos = 0;
        while pos < group.len() {
            for &(j, _) in &incoming[group[pos]] {
                if !seen[j] {
                    seen[j] = true;
                    group.push(j)
                }
            }
            pos += 1;
        }
        if group.len() > 1 || out[i].iter().any(|&(j, _)| j == i) {
            for j in group {
                cycles[j] = true
            }
        }
    }
    cycles
}
#[derive(Clone, Copy)]
struct Link {
    id: usize,
    edge: usize,
    hops: usize,
}
fn traverse(adj: &Adjacency, root: usize, impact: bool) -> Vec<Link> {
    let mut links = vec![];
    let Some(direct) = adj.get(root) else {
        return links;
    };
    links.extend(direct.iter().map(|&(id, edge)| Link { id, edge, hops: 1 }));
    if !impact {
        return links;
    }
    let mut visited = vec![false; adj.len()];
    visited[root] = true;
    let mut queue = VecDeque::from([(root, 0)]);
    while let Some((i, hops)) = queue.pop_front() {
        for &(id, edge) in &adj[i] {
            if visited[id] {
                continue;
            }
            visited[id] = true;
            queue.push_back((id, hops + 1));
            if hops > 0 {
                links.push(Link {
                    id,
                    edge,
                    hops: hops + 1,
                })
            }
        }
    }
    links
}
#[derive(Clone, Copy)]
enum Hit {
    Mode(u8),
    Command(KeyCode),
    Center(usize),
    Open,
    Impact,
    Warning,
    Link(usize),
}
#[derive(Default)]
pub struct Graph {
    mode: u8,
    still: bool,
    demo_history: bool,
    phase: u64,
    hosted_phase: bool,
    overlay: Option<bool>,
    link_cursor: usize,
    map: topology::Map,
    action: Option<(String, KeyCode)>,
    data: GraphData,
    simulation: HashMap<String, (String, super::Consumer)>,
    history: HashMap<String, Vec<f64>>,
    metadata: HashMap<String, (Option<u64>, Option<String>)>,
    incoming: Adjacency,
    out: Adjacency,
    cycles: Vec<bool>,
    derived_stages: Vec<usize>,
    links: [Vec<Link>; 2],
    wings: [Rect; 2],
    root: usize,
    side: Option<usize>,
    cursor: usize,
    cap: usize,
    impact: bool,
    hits: Vec<(Rect, Hit)>,
}
fn accessible(n: &Node) -> bool {
    n.available && n.presence == "present" && matches!(n.role.as_str(), "service" | "provider")
}
impl Graph {
    pub fn close_overlay(&mut self) -> bool {
        let handled = self.overlay.take().is_some();
        if handled {
            self.hits.clear();
        }
        handled
    }
    pub fn modal(&self) -> bool {
        self.overlay.is_some()
    }
    /// Host-driven frames must not advance on keyboard or mouse redraws.
    pub fn set_phase(&mut self, phase: u64) {
        self.hosted_phase = true;
        self.phase = phase;
    }
    pub fn set_still(&mut self, still: bool) {
        self.still = still;
    }
    pub fn tab_label(&self) -> &'static str {
        [
            "Dependencies",
            "Network topology",
            "Startup order",
            "Impact analysis",
            "Health overlay",
        ][usize::from(self.mode)]
    }
    pub fn set_topology(&mut self, enabled: bool) {
        self.map.enabled = enabled;
        if enabled && self.data.nodes.is_empty() {
            self.impact = true;
        }
        self.side = None;
        self.hits.clear();
        self.map.reset();
    }
    /// Explicit offline readings supplied by the simulation owner. Every load
    /// revokes them, even when the new Core snapshot has identical service IDs.
    pub fn set_simulation(&mut self, readings: HashMap<String, (String, super::Consumer)>) {
        self.demo_history = true;
        self.simulation = readings
            .into_iter()
            .filter_map(|(id, (status, mut reading))| {
                if !self
                    .data
                    .nodes
                    .iter()
                    .any(|n| n.service_id == id && accessible(n))
                {
                    return None;
                }
                reading.cpu = reading.cpu.filter(|v| v.is_finite() && *v >= 0.);
                Some((id, (status, reading)))
            })
            .collect();
        self.hits.clear();
    }
    /// Attach independently admitted observations to this graph snapshot. Load
    /// revokes these readings; node presence never supplies health or resources.
    pub fn set_observations(&mut self, readings: HashMap<String, (String, super::Consumer)>) {
        if self.demo_history {
            self.history.clear();
        }
        self.set_simulation(readings);
        self.demo_history = false;
        self.history
            .retain(|id, _| self.simulation.get(id).and_then(|(_, r)| r.cpu).is_some());
        for (id, (_, r)) in &self.simulation {
            if let Some(cpu) = r.cpu {
                let points = self.history.entry(id.clone()).or_default();
                if points.len() >= 60 {
                    points.remove(0);
                }
                points.push(cpu);
            }
        }
    }
    /// Explicit source-owned history; demo fixtures and live observations stay separate.
    pub fn set_history(&mut self, rows: HashMap<String, Vec<f64>>) {
        self.history = rows
            .into_iter()
            .filter_map(|(id, values)| {
                self.simulation.get(&id).and_then(|(_, r)| r.cpu)?;
                Some((
                    id,
                    values
                        .into_iter()
                        .filter(|v| v.is_finite() && *v >= 0.)
                        .rev()
                        .take(60)
                        .collect::<Vec<_>>()
                        .into_iter()
                        .rev()
                        .collect(),
                ))
            })
            .collect();
    }
    /// Version is an independently admitted installed package version.
    pub fn set_metadata(&mut self, rows: HashMap<String, (Option<u64>, Option<String>)>) {
        self.metadata = rows
            .into_iter()
            .filter(|(id, _)| {
                self.data
                    .nodes
                    .iter()
                    .any(|n| n.service_id == *id && accessible(n))
            })
            .collect();
    }
    fn simulated(&self, index: usize) -> Option<(&str, &super::Consumer)> {
        let node = self.data.nodes.get(index)?;
        self.simulation
            .get(&node.service_id)
            .map(|(status, reading)| (status.as_str(), reading))
    }
    fn node_mark(&self, index: usize) -> (&'static str, Color) {
        if let Some((status, _)) = self.simulated(index) {
            return match status {
                "healthy" => ("●", GREEN),
                "degraded" | "unhealthy" => ("▲", AMBER),
                "starting" => ("◌", LAV),
                "stopped" => ("○", DIM),
                _ => ("◇", DIM),
            };
        }
        let node = &self.data.nodes[index];
        if node.presence == "missing" {
            ("?", RED)
        } else if self.cycles[index] {
            ("↻", AMBER)
        } else if !accessible(node) {
            ("▲", AMBER)
        } else {
            ("◇", DIM)
        }
    }
    pub fn take_action(&mut self) -> Option<(String, KeyCode)> {
        self.action.take()
    }
    pub fn load(&mut self, data: GraphData) {
        self.action = None;
        self.overlay = None;
        self.simulation.clear();
        self.history.retain(|id, _| {
            data.nodes
                .iter()
                .any(|n| n.service_id == *id && accessible(n))
        });
        self.metadata.clear();
        self.map.refresh(&self.data, &data);
        let index: HashMap<_, _> = data
            .nodes
            .iter()
            .enumerate()
            .map(|(i, n)| (n.service_id.as_str(), i))
            .collect();
        // A refresh can reorder either wing without changing the selected ID.
        let target = self.side.and_then(|side| {
            let link = self.links[side].get(self.cursor)?;
            let id = index.get(self.data.nodes[link.id].service_id.as_str())?;
            Some((side, *id, self.data.edges[link.edge].kind.clone()))
        });
        let root = self.selected().and_then(|id| index.get(id)).copied();
        self.incoming = vec![vec![]; data.nodes.len()];
        self.out = vec![vec![]; data.nodes.len()];
        for (e, edge) in data.edges.iter().enumerate() {
            if let (Some(&a), Some(&b)) = (
                index.get(edge.from_service_id.as_str()),
                index.get(edge.to_service_id.as_str()),
            ) {
                self.incoming[b].push((a, e));
                self.out[a].push((b, e));
            }
        }
        self.cycles = cyclic(&self.out, &self.incoming);
        self.data = data;
        self.derived_stages = self.derive_stages();
        self.center(root.unwrap_or(0));
        if root.is_some()
            && let Some((side, id, kind)) = target
            && let Some(pos) = self.links[side]
                .iter()
                .position(|link| link.id == id && self.data.edges[link.edge].kind == kind)
        {
            self.side = Some(side);
            self.cursor = pos;
        }
    }
    pub fn select(&mut self, id: &str) {
        if let Some(i) = self.data.nodes.iter().position(|n| n.service_id == id) {
            self.center(i)
        }
    }
    pub fn selected(&self) -> Option<&str> {
        self.data
            .nodes
            .get(self.root)
            .map(|n| n.service_id.as_str())
    }
    fn center(&mut self, i: usize) {
        self.map.reveal(self.root, i);
        self.root = i;
        self.side = None;
        self.cursor = 0;
        self.hits.clear();
        self.links = [
            traverse(&self.incoming, i, self.impact),
            traverse(&self.out, i, self.impact),
        ];
    }
    /// Derived presentation stages of the admitted provider→consumer graph.
    /// These are not a Core execution plan and grant no lifecycle authority.
    fn stages(&self) -> &[usize] {
        &self.derived_stages
    }
    fn derive_stages(&self) -> Vec<usize> {
        let n = self.data.nodes.len();
        let mut pending = self.incoming.iter().map(Vec::len).collect::<Vec<_>>();
        let mut stages = vec![0; n];
        let mut ready = (0..n)
            .filter(|&i| pending[i] == 0 && accessible(&self.data.nodes[i]))
            .collect::<Vec<_>>();
        while let Some(i) = ready.pop() {
            if self.incoming[i]
                .iter()
                .any(|&(p, e)| stages[p] == 0 || self.data.edges[e].state != "satisfied")
            {
                continue;
            }
            stages[i] = 1 + self.incoming[i]
                .iter()
                .map(|&(p, _)| stages[p])
                .max()
                .unwrap_or(0);
            for &(consumer, _) in &self.out[i] {
                pending[consumer] = pending[consumer].saturating_sub(1);
                if pending[consumer] == 0 && accessible(&self.data.nodes[consumer]) {
                    ready.push(consumer);
                }
            }
        }
        stages
    }
    fn warning(&self, i: usize) -> bool {
        self.cycles[i]
            || self
                .simulated(i)
                .is_some_and(|(state, _)| matches!(state, "unhealthy" | "degraded"))
            || !accessible(&self.data.nodes[i])
            || self.incoming[i]
                .iter()
                .any(|&(_, e)| self.data.edges[e].state != "satisfied")
    }
    pub fn input(&mut self, event: Event) -> Option<String> {
        use KeyCode::*;
        if matches!(event, Event::Resize(..)) {
            self.hits.clear();
            self.map.reset();
            self.wings = [Rect::default(); 2];
            return None;
        }
        self.action = None;
        if self.overlay.is_some() {
            self.overlay_input(&event);
            return None;
        }
        let overlay_key = key(&event).or_else(|| match pointer(&event, &self.hits) {
            Some(Hit::Command(k)) => Some(k),
            _ => None,
        });
        if matches!(overlay_key, Some(Char('e' | 'w'))) {
            self.overlay = Some(overlay_key == Some(Char('w')));
            self.link_cursor = 0;
            self.hits.clear();
            return None;
        }
        let mut cmd = key(&event);
        let mode = match pointer(&event, &self.hits) {
            Some(Hit::Mode(mode)) => Some(mode),
            _ if matches!(cmd, Some(Char('D' | 'N' | 'S' | 'I' | 'H'))) => match cmd {
                Some(Char('D')) => Some(0),
                Some(Char('N')) => Some(1),
                Some(Char('S')) => Some(2),
                Some(Char('I')) => Some(3),
                _ => Some(4),
            },
            _ if cmd == Some(Tab) => Some((self.mode + 1) % 5),
            _ if cmd == Some(BackTab) => Some((self.mode + 4) % 5),
            _ => None,
        };
        if let Some(mode) = mode {
            self.mode = mode;
            self.map.enabled = true;
            if mode == 3 {
                self.impact = true;
            }
            self.center(self.root);
            return None;
        }
        if self.mode == 4 && self.simulation.is_empty() {
            if cmd == Some(Char('g')) {
                self.mode = 0;
                self.set_topology(true);
            }
            return None;
        }
        if let Some(k @ Char('r' | 'x' | 's')) = cmd.or_else(|| match pointer(&event, &self.hits) {
            Some(Hit::Command(k)) => Some(k),
            _ => None,
        }) {
            if self.side.is_none()
                && self.can_open()
                && self.data.nodes[self.root].role == "service"
                && match self.simulated(self.root) {
                    Some(("starting", _)) => false,
                    Some(("stopped", _)) => k == Char('s'),
                    _ => k != Char('s'),
                }
            {
                self.action = self.selected().map(|id| (id.to_owned(), k));
            }
            return None;
        }
        if cmd == Some(Char('g'))
            || matches!(pointer(&event, &self.hits), Some(Hit::Command(Char('g'))))
        {
            self.set_topology(!self.map.enabled);
            return None;
        }
        if self.map.enabled {
            return self.map_input(event);
        }
        if let Event::Mouse(m) = event {
            match m.kind {
                MouseEventKind::ScrollUp | MouseEventKind::ScrollDown => {
                    let side = self
                        .wings
                        .iter()
                        .position(|r| r.contains((m.column, m.row).into()))
                        .filter(|&s| !self.links[s].is_empty());
                    if self.side != side {
                        self.cursor = 0;
                        self.side = side;
                    }
                    cmd = Some(if m.kind == MouseEventKind::ScrollUp {
                        Up
                    } else {
                        Down
                    })
                }
                _ => match pointer(&event, &self.hits)? {
                    Hit::Command(k) => cmd = Some(k),
                    Hit::Center(i) => {
                        self.center(i);
                        return None;
                    }
                    Hit::Open => {
                        self.side = None;
                        cmd = Some(Enter)
                    }
                    Hit::Impact => cmd = Some(Char('i')),
                    Hit::Warning => cmd = Some(Char('w')),
                    Hit::Mode(_) | Hit::Link(_) => return None,
                },
            }
        }
        self.hits.clear();
        let n = self.data.nodes.len();
        match cmd? {
            Char('i') => {
                self.impact = !self.impact;
                self.center(self.root)
            }
            Char('w') => {
                if let Some(i) = (1..=n)
                    .map(|k| (self.root + k) % n)
                    .find(|&i| self.warning(i))
                {
                    self.center(i)
                }
            }
            Left | Right => {
                let s = usize::from(cmd == Some(Right));
                if self.side == Some(1 - s) {
                    self.side = None;
                } else if self.side.is_none() && !self.links[s].is_empty() {
                    self.side = Some(s);
                    self.cursor = 0
                }
            }
            Enter => {
                if let Some(s) = self.side {
                    self.center(self.links[s][self.cursor].id)
                } else {
                    return self
                        .data
                        .nodes
                        .get(self.root)
                        .filter(|n| accessible(n))
                        .map(|n| n.service_id.clone());
                }
            }
            k => {
                if let Some(s) = self.side {
                    self.cursor = moved(self.cursor, k, self.links[s].len(), self.cap)
                } else {
                    let i = moved(self.root, k, n, self.cap);
                    if i != self.root {
                        self.center(i)
                    }
                }
            }
        }
        None
    }
    pub fn draw(&mut self, f: &mut Frame<'_>, r: Rect) {
        self.hits.clear();
        self.wings = [Rect::default(); 2];
        if !ready(f, r) {
            return;
        }
        let mut x = r.x + 1;
        let modes = [
            "Dependencies",
            "Network topology",
            "Startup order",
            "Impact analysis",
            "Health overlay",
        ];
        let mut end = r.right() - 1;
        if modes.iter().map(|s| s.len() + 3).sum::<usize>() > usize::from(end - x) {
            end -= 7;
            for (left, label, mode) in [
                (end + 1, " ‹ ", (self.mode + 4) % 5),
                (end + 4, " › ", (self.mode + 1) % 5),
            ] {
                let hit = Rect::new(left, r.y, 3, 1);
                f.render_widget(Paragraph::new(label).fg(CYAN).bg(PANEL), hit);
                self.hits.push((hit, Hit::Mode(mode)));
            }
        }
        let mut start = 0;
        while start < usize::from(self.mode)
            && modes[start..=usize::from(self.mode)]
                .iter()
                .map(|s| s.len() + 3)
                .sum::<usize>()
                > usize::from(end - x)
        {
            start += 1;
        }
        for (mode, title) in modes.iter().enumerate().skip(start) {
            let width = title.len() as u16 + 2;
            if x + width > end {
                break;
            }
            let hit = Rect::new(x, r.y, width, 1);
            f.render_widget(
                Paragraph::new(format!(" {title} "))
                    .fg(if self.mode == mode as u8 { INK } else { DIM })
                    .bg(if self.mode == mode as u8 { FOCUS } else { BG }),
                hit,
            );
            let key = b"dnsih"[mode] as char;
            if let Some(i) = title.to_ascii_lowercase().find(key) {
                f.buffer_mut()[(x + 1 + i as u16, r.y)].set_style(
                    Style::new()
                        .fg(CYAN)
                        .add_modifier(Modifier::UNDERLINED | Modifier::BOLD),
                );
            }
            self.hits.push((hit, Hit::Mode(mode as u8)));
            x = hit.right() + 1;
        }
        let inset = u16::from(self.map.enabled);
        let r = Rect::new(
            r.x + inset,
            r.y + 1,
            r.width.saturating_sub(inset * 2),
            r.height - 1,
        );
        if !self.still && !self.hosted_phase {
            self.phase = self.phase.wrapping_add(1);
        }
        self.draw_body(f, r);
        if self.overlay.is_some() {
            self.draw_overlay(f, r);
        }
    }
    /// Draw the workspace body when the host owns the subtab strip.
    pub fn draw_focused(&mut self, f: &mut Frame<'_>, r: Rect) {
        self.hits.clear();
        if !self.still && !self.hosted_phase {
            self.phase = self.phase.wrapping_add(1);
        }
        self.draw_body(f, r);
        if self.overlay.is_some() {
            self.draw_overlay(f, r);
        }
    }
    fn draw_body(&mut self, f: &mut Frame<'_>, r: Rect) {
        if r.width < 8 || r.height < 4 {
            return;
        }
        if self.mode == 4 && self.simulation.is_empty() {
            line(
                f,
                r.x + 2,
                r.y + 3,
                r.width - 4,
                if self.mode == 1 {
                    "Network topology is unreported: these graph edges are service dependencies."
                } else if self.mode == 2 {
                    "Startup order is not reported by the admitted Core graph projection."
                } else {
                    "Health overlay is unavailable: graph availability is not service health."
                },
                DIM,
            );
            return;
        }
        let d = &self.data;
        if !self.map.enabled {
            let blocked = d.edges.iter().filter(|e| e.state == "blocked").count();
            let missing = d.nodes.iter().filter(|n| n.presence == "missing").count();
            let loops = self.cycles.iter().filter(|&&v| v).count();
            line(
                f,
                r.x + 1,
                r.y,
                r.width - 2,
                &format!(
                    "Graph {} nodes · {} edges · {blocked} blocked · {missing} missing · {loops} in cycles",
                    d.nodes.len(),
                    d.edges.len()
                ),
                CYAN,
            );
        }
        let Some(n) = d.nodes.get(self.root) else {
            line(
                f,
                r.x + 2,
                r.y + 3,
                r.width - 4,
                "No dependency nodes returned",
                DIM,
            );
            return;
        };
        if self.map.enabled {
            self.draw_map(f, r);
            return;
        }
        let w = (r.width - 10) / 3;
        let h = r.height - 6;
        let mid = r.y + 3 + h / 2;
        self.cap = (h / 4) as usize;
        let central = Rect::new(r.x + w + 5, mid - 4, r.width - w * 2 - 10, 9);
        line(
            f,
            central.x + 1,
            r.y + 1,
            central.width - 2,
            &format!("Node {} / {}", self.root + 1, d.nodes.len()),
            CYAN,
        );
        panel(f, central, "Selected", CYAN, self.side.is_none());
        let x = central.x + 2;
        let width = central.width - 4;
        line(f, x, mid - 3, width, &n.service_id, CYAN);
        line(
            f,
            x,
            mid - 2,
            width,
            &format!("{} · {}", n.role, n.presence),
            DIM,
        );
        let ok = accessible(n);
        line(
            f,
            x,
            mid - 1,
            width,
            if ok {
                "◇ available"
            } else {
                "▲ unavailable"
            },
            if ok { DIM } else { AMBER },
        );
        line(
            f,
            x,
            mid + 1,
            width,
            &format!(
                "{} in   {} out",
                self.incoming[self.root].len(),
                self.out[self.root].len()
            ),
            INK,
        );
        if self.cycles[self.root] {
            line(f, x, mid + 2, width, "↻ In cycle", AMBER)
        }
        if ok {
            line(f, x, mid + 3, width, "↵ Details", CYAN);
            self.hits.push((central, Hit::Open));
        }
        for s in 0..2 {
            let area = Rect::new(if s == 0 { r.x } else { r.right() - w }, r.y + 3, w, h);
            self.wings[s] = area;
            self.draw_wing(f, s, area, mid);
        }
        line(
            f,
            r.x + 1,
            r.bottom() - 3,
            r.width - 2,
            if self.impact {
                "Declared impact   ─▶ direct   ┄▶ indirect · shortest distance"
            } else {
                "Declared dependencies   Providers ─▶ Selected ─▶ Consumers"
            },
            DIM,
        );
        let y = r.bottom() - 1;
        if ok {
            self.hits
                .push((button(f, r.x + 1, y, " ↵ Open ", false), Hit::Open));
        }
        self.hits.push((
            button(f, r.x + 10, y, " i Impact ", self.impact),
            Hit::Impact,
        ));
        self.hits
            .push((button(f, r.x + 21, y, " w Warning ", false), Hit::Warning));
        self.hits.push((
            button(f, r.x + 33, y, " g Map ", false),
            Hit::Command(KeyCode::Char('g')),
        ));
        line(
            f,
            r.x + 42,
            y,
            r.width - 43,
            "← → Lane   ↑ ↓ Select   ↵ Follow",
            DIM,
        )
    }
    fn overlay_rows(&self) -> Vec<(usize, String)> {
        if self.data.nodes.is_empty() {
            return vec![];
        }
        if self.overlay == Some(true) {
            self.data
                .nodes
                .iter()
                .enumerate()
                .filter(|(i, _)| self.warning(*i))
                .map(|(i, n)| {
                    (
                        i,
                        format!(
                            "warning      {:<20} {}",
                            n.service_id,
                            if self.cycles[i] {
                                "dependency cycle"
                            } else if self
                                .simulated(i)
                                .is_some_and(|(state, _)| matches!(state, "degraded" | "unhealthy"))
                            {
                                "service health warning"
                            } else {
                                "missing or unavailable dependency"
                            }
                        ),
                    )
                })
                .collect()
        } else {
            self.incoming[self.root]
                .iter()
                .map(|&(i, e)| {
                    (
                        i,
                        format!(
                            "requires     {:<20} {} · {}",
                            self.data.nodes[i].service_id,
                            self.data.edges[e].kind,
                            self.data.edges[e].state
                        ),
                    )
                })
                .chain(self.out[self.root].iter().map(|&(i, e)| {
                    (
                        i,
                        format!(
                            "used by      {:<20} {} · {}",
                            self.data.nodes[i].service_id,
                            self.data.edges[e].kind,
                            self.data.edges[e].state
                        ),
                    )
                }))
                .collect()
        }
    }
    fn overlay_input(&mut self, event: &Event) {
        let rows = self.overlay_rows();
        let cmd = key(event).or_else(|| match pointer(event, &self.hits) {
            Some(Hit::Command(k)) => Some(k),
            _ => None,
        });
        if let Some(Hit::Link(i)) = pointer(event, &self.hits) {
            if let Some((id, _)) = rows.get(i) {
                let id = *id;
                self.overlay = None;
                self.center(id);
            }
            return;
        }
        match cmd {
            Some(KeyCode::Esc) => self.overlay = None,
            Some(KeyCode::Char(c @ ('e' | 'w'))) => {
                self.overlay = Some(c == 'w');
                self.link_cursor = 0;
            }
            Some(KeyCode::Enter) => {
                if let Some((id, _)) = rows.get(self.link_cursor) {
                    let id = *id;
                    self.overlay = None;
                    self.center(id);
                }
            }
            Some(k) => self.link_cursor = moved(self.link_cursor, k, rows.len(), 10),
            _ => {}
        }
        self.hits.clear();
    }
    fn draw_overlay(&mut self, f: &mut Frame<'_>, r: Rect) {
        if r.width < 12 || r.height < 8 {
            return;
        }
        let width = r.width.saturating_sub(4).min(86);
        let height = r.height.saturating_sub(2).min(23);
        let area = Rect::new(
            r.x + (r.width - width) / 2,
            r.y + (r.height - height) / 2,
            width,
            height,
        );
        f.render_widget(Clear, area);
        f.render_widget(
            Block::bordered()
                .border_type(BorderType::Rounded)
                .border_style(CYAN)
                .bg(PANEL)
                .title(if self.overlay == Some(true) {
                    " Graph warnings ".into()
                } else {
                    format!(" Connections · {} ", self.selected().unwrap_or("—"))
                }),
            area,
        );
        self.hits.clear();
        line(
            f,
            area.x + 2,
            area.y + 1,
            width - 4,
            "e Edges   w Warnings   Esc Close",
            CYAN,
        );
        self.hits.push((
            Rect::new(area.x + 2, area.y + 1, 7, 1),
            Hit::Command(KeyCode::Char('e')),
        ));
        self.hits.push((
            Rect::new(area.x + 12, area.y + 1, 10, 1),
            Hit::Command(KeyCode::Char('w')),
        ));
        self.hits.push((
            Rect::new(area.right().saturating_sub(12), area.y + 1, 10, 1),
            Hit::Command(KeyCode::Esc),
        ));
        let rows = self.overlay_rows();
        let cap = usize::from(height.saturating_sub(6)).max(1);
        self.link_cursor = self.link_cursor.min(rows.len().saturating_sub(1));
        let start = self.link_cursor / cap * cap;
        if rows.is_empty() {
            line(
                f,
                area.x + 2,
                area.y + 3,
                width - 4,
                "No connections reported",
                DIM,
            );
        }
        for (i, (_, label)) in rows.iter().enumerate().skip(start).take(cap) {
            let rect = Rect::new(area.x + 2, area.y + 3 + (i - start) as u16, width - 4, 1);
            f.render_widget(
                Paragraph::new(format!(
                    "{} {label}",
                    if i == self.link_cursor { "›" } else { " " }
                ))
                .fg(if i == self.link_cursor { CYAN } else { INK })
                .bg(if i == self.link_cursor { FOCUS } else { PANEL }),
                rect,
            );
            self.hits.push((rect, Hit::Link(i)));
        }
    }
    fn draw_wing(&mut self, f: &mut Frame<'_>, s: usize, area: Rect, mid: u16) {
        let links = &self.links[s];
        let active = self.side == Some(s);
        let start = window(if active { self.cursor } else { 0 }, links.len(), self.cap);
        let count = self.cap.min(links.len());
        let title = if s == 0 { "Providers" } else { "Consumers" };
        line(
            f,
            area.x + 1,
            area.y - 2,
            area.width - 1,
            &format!(
                "{title} · {}–{}/{}",
                (start + 1).min(links.len()),
                start + count,
                links.len()
            ),
            if active { CYAN } else { DIM },
        );
        if count == 0 {
            line(f, area.x + 2, mid, area.width - 3, "No links", DIM);
            return;
        }
        let top = mid - 2 * count as u16 + 1;
        let wire = if s == 0 { area.right() } else { area.x - 5 };
        let last = top + 4 * (count as u16 - 1) + 1;
        for y in (top + 1).min(mid)..=last.max(mid) {
            line(f, wire + 2, y, 1, "│", DIM)
        }
        for (j, l) in links.iter().skip(start).take(count).enumerate() {
            let y = top + j as u16 * 4 + 1;
            let node = &self.data.nodes[l.id];
            let e = &self.data.edges[l.edge];
            let (label, c) = if l.hops > 1 {
                (format!("{} hops", l.hops), LAV)
            } else {
                (
                    format!("{} · {}", e.kind, e.state),
                    match e.state.as_str() {
                        "satisfied" => GREEN,
                        "blocked" => RED,
                        _ => AMBER,
                    },
                )
            };
            let card = Rect::new(area.x, y - 1, area.width, 3);
            let focus = active && self.cursor == start + j;
            panel(f, card, &label, c, focus);
            let (icon, color) = if node.presence == "missing" {
                ("?", RED)
            } else if !accessible(node) {
                ("▲", AMBER)
            } else if self.cycles[l.id] {
                ("↻", AMBER)
            } else {
                ("◇", DIM)
            };
            line(f, card.x + 1, y, 1, icon, color);
            line(
                f,
                card.x + 3,
                y,
                card.width - 4,
                &node.service_id,
                if focus { CYAN } else { INK },
            );
            self.hits.push((card, Hit::Center(l.id)));
            let seg = if l.hops > 1 { "┄" } else { "─" };
            let tee = match (s, y == top + 1 && y < mid, y == last && y > mid) {
                (0, true, _) => "╮",
                (0, _, true) => "╯",
                (1, true, _) => "╭",
                (1, _, true) => "╰",
                (0, _, _) => "┤",
                _ => "├",
            };
            line(f, wire + 2, y, 1, tee, DIM);
            if s == 0 {
                line(f, wire, y, 2, &seg.repeat(2), c)
            } else {
                line(f, wire + 3, y, 2, &format!("{seg}▶"), c)
            }
        }
        let joint = if count == 1 {
            "─"
        } else if count % 2 == 1 {
            "┼"
        } else if s == 0 {
            "├"
        } else {
            "┤"
        };
        line(f, wire + 2, mid, 1, joint, CYAN);
        if s == 0 {
            line(f, wire + 3, mid, 2, "─▶", CYAN)
        } else {
            line(f, wire, mid, 2, "──", CYAN)
        }
    }
}

impl Graph {
    /// Use the same availability boundary for shell shortcuts as for Enter.
    pub fn can_open(&self) -> bool {
        self.data.nodes.get(self.root).is_some_and(accessible)
    }
}

#[cfg(test)]
mod simulation_tests {
    use super::*;
    use crossterm::event::KeyEvent;
    use ratatui::{Terminal, backend::TestBackend};
    fn data(available: bool) -> GraphData {
        GraphData {
            nodes: ["api", "postgres", "redis", "nats", "auth", "web", "traefik"]
                .into_iter()
                .map(|id| Node {
                    service_id: id.into(),
                    role: "service".into(),
                    presence: "present".into(),
                    available: id != "api" || available,
                })
                .collect(),
            edges: [
                ("postgres", "api"),
                ("redis", "api"),
                ("nats", "api"),
                ("postgres", "auth"),
                ("api", "web"),
                ("web", "traefik"),
            ]
            .into_iter()
            .map(|(from, to)| Edge {
                from_service_id: from.into(),
                to_service_id: to.into(),
                kind: "provider".into(),
                state: "satisfied".into(),
            })
            .collect(),
        }
    }
    fn readings() -> HashMap<String, (String, super::super::Consumer)> {
        HashMap::from([
            (
                "api".into(),
                (
                    "healthy".into(),
                    super::super::Consumer {
                        cpu: Some(6.3),
                        mib: Some(429),
                        port: Some(8080),
                    },
                ),
            ),
            (
                "foreign".into(),
                (
                    "healthy".into(),
                    super::super::Consumer {
                        cpu: Some(99.),
                        mib: Some(9999),
                        port: Some(9999),
                    },
                ),
            ),
        ])
    }
    fn render(graph: &mut Graph) -> String {
        let mut terminal = Terminal::new(TestBackend::new(128, 39)).unwrap();
        terminal.draw(|f| graph.draw(f, f.area())).unwrap();
        terminal
            .backend()
            .buffer()
            .content
            .iter()
            .map(|c| c.symbol())
            .collect()
    }
    #[test]
    fn explicit_offline_readings_never_survive_an_identically_named_live_load() {
        let mut graph = Graph::default();
        graph.set_topology(true);
        graph.load(data(true));
        assert!(render(&mut graph).contains("Health: unreported"));
        graph.set_simulation(readings());
        assert_eq!(graph.simulation.len(), 1);
        let screen = render(&mut graph);
        assert!(
            screen.contains("healthy")
                && screen.contains(":8080")
                && screen.contains("CPU  6.3%")
                && screen.contains("429 MiB")
        );
        assert!(!screen.contains("9999"));
        graph.load(data(true));
        let screen = render(&mut graph);
        assert!(screen.contains("Health: unreported") && screen.contains("CPU —"));
        assert!(!screen.contains("6.3%") && !screen.contains("429 MiB"));
    }
    #[test]
    fn requires_are_direct_while_stop_impact_includes_transitive_consumers() {
        let mut graph = Graph::default();
        graph.set_topology(true);
        graph.load(data(true));
        graph.set_simulation(readings());
        let screen = render(&mut graph);
        assert!(screen.contains("REQUIRES · 3") && screen.contains("STOP IMPACT · 2"));
        graph.input(Event::Key(KeyEvent::new(
            KeyCode::Char('i'),
            KeyModifiers::NONE,
        )));
        let screen = render(&mut graph);
        assert!(screen.contains("REQUIRES · 3") && screen.contains("USED BY · 1"));
    }
    #[test]
    fn readings_cannot_make_unavailable_nodes_actionable_or_enable_unreported_modes() {
        let mut graph = Graph::default();
        graph.set_topology(true);
        graph.load(data(false));
        graph.set_simulation(readings());
        assert!(graph.simulation.is_empty());
        graph.input(Event::Key(KeyEvent::new(
            KeyCode::Char('r'),
            KeyModifiers::NONE,
        )));
        assert!(graph.take_action().is_none());
        graph.load(data(true));
        graph.set_simulation(readings());
        graph.input(Event::Key(KeyEvent::new(
            KeyCode::Char('H'),
            KeyModifiers::NONE,
        )));
        assert!(render(&mut graph).contains("healthy"));
        graph.load(data(true));
        assert!(render(&mut graph).contains("Health overlay is unavailable"));
    }
    #[test]
    fn live_observations_and_connections_follow_the_loaded_snapshot() {
        let mut graph = Graph::default();
        graph.set_topology(true);
        graph.set_still(true);
        graph.load(data(true));
        graph.select("api");
        graph.set_observations(readings());
        assert!(render(&mut graph).contains("6.3%"));
        graph.input(Event::Key(crossterm::event::KeyEvent::new(
            KeyCode::Char('e'),
            KeyModifiers::NONE,
        )));
        assert!(render(&mut graph).contains("Connections"));
        graph.input(Event::Key(crossterm::event::KeyEvent::new(
            KeyCode::Esc,
            KeyModifiers::NONE,
        )));
        graph.load(data(true));
        assert!(!render(&mut graph).contains("6.3%"));
        graph.load(GraphData::default());
        graph.input(Event::Key(crossterm::event::KeyEvent::new(
            KeyCode::Char('e'),
            KeyModifiers::NONE,
        )));
        render(&mut graph);
    }
    #[test]
    fn motion_changes_wire_tint_and_still_freezes_frames() {
        let mut graph = Graph::default();
        graph.set_topology(true);
        graph.load(data(true));
        graph.set_observations(
            graph
                .data
                .nodes
                .iter()
                .map(|n| {
                    (
                        n.service_id.clone(),
                        ("healthy".into(), super::super::Consumer::default()),
                    )
                })
                .collect(),
        );
        let mut terminal =
            ratatui::Terminal::new(ratatui::backend::TestBackend::new(128, 40)).unwrap();
        let mut snapshot = |g: &mut Graph| {
            terminal.draw(|f| g.draw_focused(f, f.area())).unwrap();
            terminal.backend().buffer().clone()
        };
        let moving = snapshot(&mut graph);
        assert!((0..24).any(|_| snapshot(&mut graph) != moving));
        graph.set_still(true);
        let frozen = snapshot(&mut graph);
        assert_eq!(frozen, snapshot(&mut graph));
    }
    #[test]
    fn observed_history_is_bounded_and_never_reuses_demo_history() {
        let mut graph = Graph::default();
        graph.load(data(true));
        graph.set_observations(readings());
        assert_eq!(graph.history["api"].len(), 1);
        graph.load(data(true));
        graph.set_observations(readings());
        assert_eq!(graph.history["api"].len(), 2);
        graph.set_simulation(readings());
        graph.set_history(HashMap::from([("api".into(), vec![1., 2., 3.])]));
        graph.load(data(true));
        graph.set_observations(readings());
        assert_eq!(graph.history["api"].len(), 1);
        let mut missing = readings();
        missing.get_mut("api").unwrap().1.cpu = None;
        graph.set_observations(missing);
        assert!(!graph.history.contains_key("api"));
        graph.load(GraphData::default());
        assert!(graph.history.is_empty());
    }
    #[test]
    fn declared_ports_and_derived_stages_are_not_live_network_or_execution_claims() {
        let mut graph = Graph::default();
        graph.set_topology(true);
        graph.load(data(true));
        graph.select("api");
        graph.input(Event::Key(KeyEvent::new(
            KeyCode::Char('N'),
            KeyModifiers::NONE,
        )));
        let network = render(&mut graph);
        assert!(network.contains("Declared ports · static"));
        assert!(!network.contains("Network topology is unreported"));
        graph.input(Event::Key(KeyEvent::new(
            KeyCode::Char('S'),
            KeyModifiers::NONE,
        )));
        let stages = render(&mut graph);
        assert!(stages.contains("Derived dependency stage"));
        assert!(!stages.contains("Core execution plan"));
        let mut broken = data(true);
        broken.edges[0].state = "blocked".into();
        graph.load(broken);
        assert_eq!(graph.stages()[graph.root], 0);
        assert!(render(&mut graph).contains("! Blocked · w"));
        graph.load(data(true));
        graph.set_simulation(readings());
        assert!(render(&mut graph).contains("Stage "));
    }
}
