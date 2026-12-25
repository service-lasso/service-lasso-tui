//! Page-local placement and pointer transforms for the dependency overview.
//! The focused view always traverses the full dependency snapshot.
use super::*;
const PAGE: usize = 12;
type Point = (i32, i32);
#[derive(Default)]
pub(super) struct Map {
    pub(super) enabled: bool,
    canvas: Rect,
    pan: Point,
    level: i32,
    drag: Option<Point>,
    // Selecting a clipped node returns the map to fit.
    visible: Vec<usize>,
}

impl Map {
    pub(super) fn reset(&mut self) {
        *self = Self {
            enabled: self.enabled,
            ..Default::default()
        }
    }
    pub(super) fn refresh(&mut self, old: &GraphData, new: &GraphData) {
        if !old
            .nodes
            .iter()
            .map(|n| &n.service_id)
            .eq(new.nodes.iter().map(|n| &n.service_id))
        {
            self.reset();
        }
        self.drag = None;
    }
    pub(super) fn reveal(&mut self, old: usize, id: usize) {
        if old != id && (old / PAGE != id / PAGE || !self.visible.contains(&id)) {
            self.reset()
        }
    }
    fn zoom(&mut self, step: i32, at: Point) {
        let prev = 4 + self.level;
        self.level = (self.level + step).clamp(-2, 6);
        let next = 4 + self.level;
        let scale = |n: i32, offset: i32, mid: i32| n - mid + (offset + mid - n) * next / prev;
        let center = center(self.canvas);
        self.pan = (
            scale(at.0, self.pan.0, center.0),
            scale(at.1, self.pan.1, center.1),
        );
        self.clamp();
    }
    fn clamp(&mut self) {
        let x = i32::from(self.canvas.width) * 2;
        let y = i32::from(self.canvas.height) * 2;
        self.pan = (self.pan.0.clamp(-x, x), self.pan.1.clamp(-y, y))
    }
}
fn center(r: Rect) -> Point {
    (i32::from(r.x + r.width / 2), i32::from(r.y + r.height / 2))
}

// Providers are placed first. A cycle is broken for placement only, never
// removed from the edges or the warning/impact calculations.
fn slots(g: &Graph, range: std::ops::Range<usize>) -> Vec<(usize, Point)> {
    if g.data.nodes.len() <= PAGE {
        const GRID: [Point; PAGE] = [
            (0, 1),
            (1, 1),
            (2, 1),
            (2, 3),
            (1, 0),
            (0, 2),
            (3, 0),
            (3, 1),
            (3, 3),
            (3, 2),
            (1, 3),
            (0, 3),
        ];
        return range
            .map(|i| (i, (GRID[i].0 * 2 - 3, GRID[i].1 * 2 - 3)))
            .collect();
    }
    let mut left: Vec<_> = range.clone().collect();
    let mut assigned = Vec::new();
    let mut ranks = [0; PAGE];
    let mut columns = [0; 4];
    while !left.is_empty() {
        let index = (0..left.len())
            .min_by_key(|&k| {
                let i = left[k];
                let remaining = g.incoming[i]
                    .iter()
                    .filter(|(j, _)| left.contains(j))
                    .count();
                (
                    remaining,
                    remaining > 0 && ranks[i - range.start] == 0,
                    ranks[i - range.start],
                    std::cmp::Reverse(g.out[i].len()),
                )
            })
            .unwrap_or(0);
        let i = left.remove(index);
        let rank = ranks[i - range.start];
        let col = (0..4)
            .filter(|&x| columns[x] < 3)
            .min_by_key(|&x| (x.abs_diff(rank), x < rank, columns[x]))
            .unwrap_or(0);
        assigned.push((i, col, columns[col]));
        columns[col] += 1;
        for &(j, _) in &g.out[i] {
            if range.contains(&j) {
                ranks[j - range.start] = ranks[j - range.start].max((col + 1).min(3))
            }
        }
    }
    let used = columns.iter().rposition(|&n| n > 0).unwrap_or(0) as i32;
    assigned
        .into_iter()
        .map(|(i, col, row)| {
            let x = used - 2 * col as i32;
            let y = 2 * row - columns[col] + 1;
            (i, (x, y))
        })
        .collect()
}

impl Graph {
    pub(super) fn map_input(&mut self, event: Event) -> Option<String> {
        use KeyCode::*;
        let mut cmd = key(&event);
        if let Event::Mouse(m) = event {
            let p = (i32::from(m.column), i32::from(m.row));
            let inside = self.map.canvas.contains((m.column, m.row).into());
            match m.kind {
                MouseEventKind::ScrollUp | MouseEventKind::ScrollDown if inside => {
                    self.map.zoom(
                        if m.kind == MouseEventKind::ScrollUp {
                            1
                        } else {
                            -1
                        },
                        p,
                    );
                    self.hits.clear();
                    return None;
                }
                MouseEventKind::Down(MouseButton::Left) => {
                    self.map.drag = None;
                    match pointer(&event, &self.hits) {
                        Some(Hit::Command(k)) => cmd = Some(k),
                        Some(Hit::Center(i)) => {
                            self.center(i);
                            return None;
                        }
                        None if inside => self.map.drag = Some(p),
                        _ => return None,
                    }
                }
                MouseEventKind::Drag(MouseButton::Left) => {
                    if let Some(last) = self.map.drag {
                        self.map.pan.0 += p.0 - last.0;
                        self.map.pan.1 += p.1 - last.1;
                        self.map.drag = Some(p);
                        self.map.clamp();
                    }
                }
                MouseEventKind::Up(_) => self.map.drag = None,
                _ => return None,
            }
        }
        let n = self.data.nodes.len();
        if n == 0 {
            return None;
        }
        self.hits.clear();
        let c = center(self.map.canvas);
        match cmd? {
            Enter if self.can_open() => return self.selected().map(str::to_owned),
            Char('i') => {
                self.impact = !self.impact;
                self.mode = if self.impact { 3 } else { 0 };
                self.center(self.root)
            }
            Char('w') => {
                if let Some(i) = (1..=n)
                    .map(|s| (self.root + s) % n)
                    .find(|&i| self.warning(i))
                {
                    self.center(i)
                }
            }
            Char('+' | '=') => self.map.zoom(1, c),
            Char('-') => self.map.zoom(-1, c),
            Char('f' | '0') => self.map.reset(),
            Char('H') => self.map.pan.0 += 5,
            Char('L') => self.map.pan.0 -= 5,
            Char('K') => self.map.pan.1 += 2,
            Char('J') => self.map.pan.1 -= 2,
            Left | Right => {
                let side = usize::from(cmd == Some(Right));
                if let Some(link) = self.links[side].first() {
                    self.center(link.id)
                }
            }
            k => self.center(moved(self.root, k, n, PAGE)),
        }
        self.map.clamp();
        None
    }

    pub(super) fn draw_map(&mut self, f: &mut Frame<'_>, r: Rect) {
        let n = self.data.nodes.len();
        let rail = if r.width >= 99 {
            (r.width / 5).clamp(22, 34) + 1
        } else {
            0
        };
        let frame = Rect::new(r.x, r.y, r.width - rail, r.height);
        map_panel(f, frame, "Topology", CYAN, false);
        let body = Rect::new(frame.x + 1, frame.y + 1, frame.width - 2, frame.height - 3);
        f.buffer_mut().set_style(body, Style::new().bg(BG));
        if frame.width > 61 {
            line(f, frame.x + 13, frame.y, 14, &format!(" {n} nodes "), DIM);
        }
        let page = self.root / PAGE;
        let range = page * PAGE..((page + 1) * PAGE).min(n);
        let points = slots(self, range.clone());
        self.map.visible.clear();
        self.map.canvas = body;
        let pan = self.map.pan;
        let mid = center(body);
        let scale = 4 + self.map.level;
        let card_w = (i32::from(body.width) / 4 - 5).clamp(14, 26);
        let card_h = ((i32::from(body.height) - 3) / 4).clamp(3, 6);
        let fit = |p: Point| {
            let x =
                card_w / 2 + 1 + (((p.0 + 3) / 2) * (i32::from(body.width) - card_w - 2) + 1) / 3
                    - i32::from(body.width) / 2;
            let y = card_h / 2 + (((p.1 + 3) / 2) * (i32::from(body.height) - card_h) + 1) / 3
                - i32::from(body.height) / 2;
            (mid.0 + x * scale / 4 + pan.0, mid.1 + y * scale / 4 + pan.1)
        };
        let positions: Vec<_> = points.iter().map(|&(i, p)| (i, fit(p))).collect();
        let mut cx = frame.right().saturating_sub(37).max(frame.x + 1);
        for (label, key, color) in [
            (
                (if self.impact { " Impact " } else { " Direct " }).to_owned(),
                KeyCode::Char('i'),
                CYAN,
            ),
            (" − ".into(), KeyCode::Char('-'), INK),
            (format!("{:3}%", scale * 25), KeyCode::Null, INK),
            (" + ".into(), KeyCode::Char('+'), INK),
            (" Fit ".into(), KeyCode::Char('f'), CYAN),
            (" Reset ".into(), KeyCode::Char('0'), DIM),
        ] {
            let width = label.chars().count() as u16;
            if cx + width > frame.right() {
                break;
            }
            line(f, cx, frame.y, width, &label, color);
            if key != KeyCode::Null {
                self.hits
                    .push((Rect::new(cx, frame.y, width, 1), Hit::Command(key)));
            }
            cx += width + 1;
        }
        for y in (body.y + 1..body.bottom()).step_by(3) {
            for x in (body.x + 2..body.right()).step_by(6) {
                f.buffer_mut()[(x, y)].set_symbol("·").set_fg(LINE);
            }
        }
        let mut paths = vec![];
        let mut external = 0;
        for &(i, a) in &positions {
            for &(j, e) in &self.out[i] {
                if let Some(&(_, b)) = positions.iter().find(|(id, _)| *id == j) {
                    paths.push((i, j, e, a, b));
                } else {
                    external += 1;
                }
            }
            external += self.incoming[i]
                .iter()
                .filter(|(j, _)| !range.contains(j))
                .count();
        }
        paths.sort_by_key(|&(i, j, _, _, _)| i == self.root || j == self.root);
        for (i, j, e, a, b) in paths {
            let requires = |id| self.links[0].iter().any(|l| l.id == id);
            let affected = |id| self.links[1].iter().any(|l| l.id == id);
            let color = match self.data.edges[e].state.as_str() {
                "blocked" => RED,
                "unknown" => AMBER,
                _ if requires(i) && (j == self.root || self.impact && requires(j)) => CYAN,
                _ if affected(j) && (i == self.root || self.impact && affected(i)) => AMBER,
                _ => DIM,
            };
            // This view follows consumer → requirement, as the Go lab legend
            // states. The admitted Core edges remain provider → consumer.
            wire(
                f,
                body,
                b,
                a,
                (card_w, card_h),
                color,
                (!self.still).then_some(self.phase + e as u64 * 7),
            );
        }
        for &(i, (x, y)) in &positions {
            let left = x - card_w / 2;
            let top = y - card_h / 2;
            if left < i32::from(body.x)
                || top < i32::from(body.y)
                || left + card_w > i32::from(body.right())
                || top + card_h > i32::from(body.bottom())
            {
                continue;
            }
            let card = Rect::new(left as u16, top as u16, card_w as u16, card_h as u16);
            let node = &self.data.nodes[i];
            let focused = i == self.root;
            let accent = if focused || self.links[0].iter().any(|l| l.id == i) {
                CYAN
            } else if self.links[1].iter().any(|l| l.id == i) {
                AMBER
            } else {
                LINE
            };
            f.render_widget(Clear, card);
            map_panel(f, card, "", accent, focused);
            let (mark, color) = self.node_mark(i);
            if focused {
                line(f, card.x, card.y + 1, 1, "▌", CYAN);
            }
            line(f, card.x + 1, card.y + 1, 1, mark, color);
            line(
                f,
                card.x + 3,
                card.y + 1,
                card.width - 4,
                &node.service_id,
                if focused { CYAN } else { INK },
            );
            let simulation = self.simulated(i);
            if card_h >= 4 {
                let label = simulation.map(|(status, _)| status).unwrap_or_else(|| {
                    if node.presence == "missing" {
                        "missing"
                    } else if accessible(node) {
                        "available"
                    } else {
                        "unavailable"
                    }
                });
                let port = simulation
                    .and_then(|(_, r)| r.port)
                    .map(|p| format!(":{p}"));
                if label.len() + port.as_ref().map_or(0, String::len) + 3 <= usize::from(card.width)
                {
                    line(f, card.x + 1, card.y + 2, card.width - 2, label, color);
                }
                if let Some(port) = port {
                    let w = port.len() as u16;
                    line(f, card.right() - 1 - w, card.y + 2, w, &port, DIM);
                }
            }
            if card_h >= 5 {
                let cpu = simulation
                    .and_then(|(_, r)| r.cpu)
                    .map(|v| format!("{v:.1}% CPU"))
                    .unwrap_or_else(|| "CPU —".into());
                line(f, card.x + 1, card.y + 3, card.width - 2, &cpu, DIM);
            }
            if card_h >= 6 {
                let memory = simulation
                    .and_then(|(_, r)| r.mib)
                    .map(|v| format!("{v} MiB"))
                    .unwrap_or_else(|| "RAM —".into());
                line(f, card.x + 1, card.y + 4, card.width - 2, &memory, DIM);
            }
            self.hits.push((card, Hit::Center(i)));
            self.map.visible.push(i);
        }
        let y = frame.bottom() - 2;
        let blocked = self
            .data
            .edges
            .iter()
            .filter(|e| e.state == "blocked")
            .count();
        let missing = self
            .data
            .nodes
            .iter()
            .filter(|n| n.presence == "missing")
            .count();
        let loops = self.cycles.iter().filter(|&&v| v).count();
        if external > 0 {
            line(
                f,
                frame.x + 2,
                y,
                frame.width - 4,
                &format!(
                    "{external} off-page links · Page {} / {}",
                    page + 1,
                    n.div_ceil(PAGE)
                ),
                DIM,
            );
        } else if blocked + missing + loops > 0 {
            line(
                f,
                frame.x + 2,
                y,
                frame.width - 4,
                &format!("{blocked} blocked · {missing} missing · {loops} in cycles"),
                AMBER,
            );
        } else {
            line(f, frame.x + 2, y, 14, "─▶ Requires", CYAN);
            line(f, frame.x + 16, y, 16, "─▶ Dependents", AMBER);
            if rail > 0 {
                line(
                    f,
                    frame.x + 32,
                    y,
                    frame.width - 34,
                    "Drag to move · Wheel to zoom",
                    DIM,
                );
            } else {
                line(
                    f,
                    frame.x + 32,
                    y,
                    frame.width - 34,
                    &self.data.nodes[self.root].service_id,
                    DIM,
                );
            }
        }
        if rail > 0 {
            self.map_rail(
                f,
                Rect::new(frame.right() + 1, frame.y, rail - 1, frame.height),
            );
        }
    }
    fn map_rail(&mut self, f: &mut Frame<'_>, r: Rect) {
        let node = &self.data.nodes[self.root];
        map_panel(f, r, "Inspector", DIM, false);
        let x = r.x + 2;
        let width = r.width - 4;
        line(
            f,
            x,
            r.y + 2,
            width,
            &format!("{} ↗", node.service_id),
            CYAN,
        );
        let simulation = self.simulated(self.root);
        let (status, color) = simulation
            .map(|(status, r)| {
                (
                    r.port
                        .map(|p| format!("{status} :{p}"))
                        .unwrap_or_else(|| status.into()),
                    self.node_mark(self.root).1,
                )
            })
            .unwrap_or_else(|| ("Health: unreported".into(), DIM));
        line(f, x, r.y + 3, width, &status, color);
        let mut y = r.y + 5;
        if r.height >= 26 {
            let cpu = simulation
                .and_then(|(_, r)| r.cpu)
                .map(|v| format!("{v:.1}%"))
                .unwrap_or_else(|| "CPU —".into());
            let memory = simulation
                .and_then(|(_, r)| r.mib)
                .map(|v| format!("{v} MiB"))
                .unwrap_or_else(|| "RAM —".into());
            line(f, x, y, width, &format!("{cpu} · {memory}"), INK);
            y += 2;
        }
        let requires = self.incoming[self.root]
            .iter()
            .map(|&(id, edge)| Link { id, edge, hops: 1 })
            .collect::<Vec<_>>();
        // The lab lists affected consumers in service order, independently
        // of which dependency path first reached them.
        let mut affected = self.links[1].clone();
        affected.sort_unstable_by_key(|link| link.id);
        for (links, title, color) in [
            (&requires, "REQUIRES", CYAN),
            (
                &affected,
                if self.impact {
                    "AFFECTED BY STOP"
                } else {
                    "USED BY"
                },
                AMBER,
            ),
        ] {
            if y >= r.bottom() - 3 {
                break;
            }
            line(f, x, y, width, &format!("{title} · {}", links.len()), color);
            y += 1;
            for l in links {
                if y >= r.bottom() - 3 {
                    break;
                }
                let target = &self.data.nodes[l.id];
                let (mark, color) = self.node_mark(l.id);
                line(f, x, y, 1, mark, color);
                line(
                    f,
                    x + 2,
                    y,
                    width - 2,
                    &format!(
                        "{:<w$} ›",
                        target.service_id,
                        w = usize::from(width.saturating_sub(4))
                    ),
                    INK,
                );
                self.hits
                    .push((Rect::new(x, y, width, 1), Hit::Center(l.id)));
                y += 1;
            }
            y += 1;
        }
        if self.can_open() && node.role == "service" {
            let y = r.bottom() - 2;
            match self.simulated(self.root) {
                Some(("starting", _)) => {
                    line(f, x, y, 9, "Starting…", LAV);
                    return;
                }
                Some(("stopped", _)) => {
                    line(f, x, y, 9, "[s] Start", GREEN);
                    self.hits
                        .push((Rect::new(x, y, 9, 1), Hit::Command(KeyCode::Char('s'))));
                    return;
                }
                _ => {}
            }
            line(f, x, y, 8, "Restart", CYAN);
            line(f, x + 10, y, 5, "Stop", RED);
            self.hits
                .push((Rect::new(x, y, 8, 1), Hit::Command(KeyCode::Char('r'))));
            self.hits
                .push((Rect::new(x + 10, y, 5, 1), Hit::Command(KeyCode::Char('x'))));
        }
    }
}

fn wire(
    f: &mut Frame<'_>,
    bounds: Rect,
    a: Point,
    b: Point,
    size: (i32, i32),
    color: Color,
    phase: Option<u64>,
) {
    let (w, h) = size;
    let mut dot = |x: i32, y: i32, s: &str| {
        if x >= i32::from(bounds.x)
            && x < i32::from(bounds.right())
            && y >= i32::from(bounds.y)
            && y < i32::from(bounds.bottom())
        {
            let cell = &mut f.buffer_mut()[(x as u16, y as u16)];
            // Merge shared orthogonal trunks without erasing arrowheads.
            const JOINTS: [&str; 16] = [
                " ", " ", " ", "─", " ", "╯", "╰", "┴", " ", "╮", "╭", "┬", "│", "┤", "├", "┼",
            ];
            let mask = |glyph: &str| JOINTS.iter().position(|&item| item == glyph).unwrap_or(0);
            if matches!(cell.symbol(), "▶" | "◀" | "↻") {
                return;
            }
            let glyph = if mask(s) > 0 {
                JOINTS[mask(s) | mask(cell.symbol())]
            } else {
                s
            };
            let tint = if phase.is_some_and(|p| {
                (p + (x - i32::from(bounds.x)).unsigned_abs() as u64
                    + (y - i32::from(bounds.y)).unsigned_abs() as u64)
                    % 24
                    < 3
            }) {
                INK
            } else {
                color
            };
            cell.set_symbol(glyph).set_fg(tint);
        }
    };
    if a.0 == b.0 {
        if a == b {
            dot(a.0 + w - w / 2, a.1, "↻");
            return;
        }
        let x = a.0 + w - w / 2;
        for y in a.1.min(b.1) + 1..a.1.max(b.1) {
            dot(x + 1, y, "│")
        }
        dot(x, a.1, "─");
        dot(x + 1, a.1, if a.1 < b.1 { "╮" } else { "╯" });
        dot(x + 1, b.1, if a.1 < b.1 { "╯" } else { "╮" });
        dot(x, b.1, "◀");
        return;
    }
    let right = b.0 > a.0;
    let start = if right {
        a.0 + w - w / 2
    } else {
        a.0 - w / 2 - 1
    };
    let end = if right {
        b.0 - w / 2 - 1
    } else {
        b.0 + w - w / 2
    };
    let sign = if right { 1 } else { -1 };
    let span = (b.0 - a.0).abs() > w * 2 + 4;
    // Use a bend next to each endpoint when the edge crosses a full column.
    let mid = if span {
        start + sign
    } else {
        (start + end) / 2
    };
    let cross = if span {
        a.1 + if a.1 > b.1 { -1 } else { 1 } * (h / 2 + 1)
    } else {
        b.1
    };
    let far = if span { end - sign } else { end };
    for x in start.min(mid)..=start.max(mid) {
        if x != mid {
            dot(x, a.1, "─")
        }
    }
    for y in a.1.min(cross) + 1..a.1.max(cross) {
        dot(mid, y, "│")
    }
    for x in mid.min(far) + 1..mid.max(far) {
        dot(x, cross, "─")
    }
    let turn = |start: bool, down: bool| match (right == start, down) {
        (true, true) => "╮",
        (true, false) => "╯",
        (false, true) => "╭",
        _ => "╰",
    };
    if cross != a.1 {
        dot(mid, a.1, turn(true, cross > a.1));
        dot(mid, cross, turn(false, cross < a.1))
    } else {
        dot(mid, a.1, "─")
    }
    if far != end {
        if cross != b.1 {
            for y in cross.min(b.1) + 1..cross.max(b.1) {
                dot(far, y, "│")
            }
            dot(far, cross, turn(true, b.1 > cross));
            dot(far, b.1, turn(false, b.1 < cross));
        } else {
            dot(far, b.1, "─")
        }
    }
    dot(end, b.1, if right { "▶" } else { "◀" });
}

fn map_panel(f: &mut Frame<'_>, r: Rect, title: &str, accent: Color, active: bool) {
    let mut block = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(Style::new().fg(accent))
        .bg(if active { FOCUS } else { PANEL });
    if !title.is_empty() {
        block = block.title(format!("─ {title} ").fg(accent));
    }
    f.render_widget(block, r);
}
