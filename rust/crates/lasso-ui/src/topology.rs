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
        let rail = if r.width >= 116 { 30 } else { 0 };
        let frame = Rect::new(r.x, r.y + 1, r.width - rail, r.height - 1);
        map_panel(f, frame, &format!("Topology · {n} nodes"), CYAN, false);
        let body = Rect::new(frame.x + 1, frame.y + 2, frame.width - 2, frame.height - 5);
        f.buffer_mut().set_style(body, Style::new().bg(BG));
        let page = self.root / PAGE;
        let start = page * PAGE;
        let range = start..(start + PAGE).min(n);
        let points = slots(self, range.clone());
        let map = &mut self.map;
        map.visible.clear();
        map.canvas = body;
        let mid = center(body);
        let scale = 4 + map.level;
        let extent = points.iter().map(|(_, p)| p.0.abs()).max().unwrap_or(0) + 1;
        let step_x = (i32::from(body.width) / extent).min(38) * scale / 4;
        let step_y = (i32::from(body.height) / 3).min(13) * scale / 4;
        let card_w = (step_x - 5).clamp(6, 29);
        let card_h = if step_y >= 7 {
            6
        } else if step_y >= 6 {
            5
        } else if step_y >= 3 {
            3
        } else {
            1
        };
        let fit = |p: Point| {
            (
                mid.0 + p.0 * step_x / 2 + map.pan.0,
                mid.1 + p.1 * step_y / 2 + map.pan.1,
            )
        };
        let positions: Vec<_> = points.iter().map(|&(i, p)| (i, fit(p))).collect();
        let status = format!(
            "Node {} / {}   ·   Page {} / {}   ·   {}%   ·   {}",
            self.root + 1,
            n,
            page + 1,
            n.div_ceil(PAGE),
            scale * 25,
            self.data.nodes[self.root].service_id
        );
        line(f, frame.x + 1, frame.y + 1, frame.width - 2, &status, CYAN);
        for y in (body.y..body.bottom()).step_by(2) {
            for x in (body.x..body.right()).step_by(5) {
                f.buffer_mut()[(x, y)].set_symbol("·").set_fg(LINE);
            }
        }
        // Paint selected dependencies last to keep the current path legible.
        let mut paths = vec![];
        let mut external = 0;
        for &(i, a) in &positions {
            for &(j, e) in &self.out[i] {
                if let Some(&(_, b)) = positions.iter().find(|(id, _)| *id == j) {
                    paths.push((i, j, e, a, b));
                } else {
                    external += 1
                }
            }
            external += self.incoming[i]
                .iter()
                .filter(|(j, _)| !range.contains(j))
                .count();
        }
        paths.sort_by_key(|&(i, j, _, _, _)| i == self.root || j == self.root);
        for (i, j, e, a, b) in paths {
            let color = match self.data.edges[e].state.as_str() {
                "blocked" => RED,
                "unknown" => AMBER,
                _ if j == self.root => CYAN,
                _ if i == self.root => GREEN,
                _ => DIM,
            };
            wire(f, body, a, b, card_w, card_h, color);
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
            let accent = if focused {
                CYAN
            } else if self.links[0].iter().any(|l| l.id == i) {
                LAV
            } else if self.links[1].iter().any(|l| l.id == i) {
                GREEN
            } else {
                DIM
            };
            let (mark, color) = if node.presence == "missing" {
                ("?", RED)
            } else if self.cycles[i] {
                ("↻", AMBER)
            } else if !accessible(node) {
                ("▲", AMBER)
            } else {
                ("◇", DIM)
            };
            f.render_widget(Clear, card);
            if card_h > 1 {
                map_panel(f, card, if focused { "◆" } else { "" }, accent, focused)
            } else {
                f.buffer_mut()
                    .set_style(card, Style::new().bg(if focused { FOCUS } else { PANEL }));
            }
            let row = if card_h == 1 { card.y } else { card.y + 1 };
            line(f, card.x + 1, row, 1, mark, color);
            line(
                f,
                card.x + 3,
                row,
                card.width - 4,
                &node.service_id,
                if focused { CYAN } else { INK },
            );
            if card_h >= 5 {
                line(
                    f,
                    card.x + 2,
                    row + 1,
                    card.width - 3,
                    if node.presence == "missing" {
                        "missing"
                    } else {
                        &node.role
                    },
                    DIM,
                );
                line(
                    f,
                    card.x + 2,
                    row + 2,
                    card.width - 3,
                    &format!("{} in · {} out", self.incoming[i].len(), self.out[i].len()),
                    accent,
                );
                if card_h == 6 {
                    line(f, card.x + 2, row + 3, card.width - 3, "CPU —   RAM —", DIM);
                }
            }
            self.hits.push((card, Hit::Center(i)));
            map.visible.push(i);
        }
        let y = frame.bottom() - 3;
        let hint = format!(
            "{external} off-page links · ← inputs  → outputs · ↑ ↓ select · drag pan · PgUp/Dn"
        );
        line(f, frame.x + 1, y, frame.width - 2, &hint, DIM);
        let mut x = frame.x + 1;
        for (label, k) in [
            (" g Focus ", KeyCode::Char('g')),
            (" i Impact ", KeyCode::Char('i')),
            (" w Warning ", KeyCode::Char('w')),
            (" − ", KeyCode::Char('-')),
            (" + ", KeyCode::Char('+')),
            (" f Fit ", KeyCode::Char('f')),
            (" ‹ ", KeyCode::PageUp),
            (" › ", KeyCode::PageDown),
            (" ↵ Open ", KeyCode::Enter),
        ] {
            if k == KeyCode::Enter && !self.can_open() {
                continue;
            }
            let b = button(f, x, y + 1, label, self.impact && k == KeyCode::Char('i'));
            self.hits.push((b, Hit::Command(k)));
            x = b.right() + 1;
        }
        if rail > 0 {
            let info = Rect::new(frame.right(), frame.y, rail, frame.height);
            self.map_rail(f, info, &points);
        }
    }
    fn map_rail(&mut self, f: &mut Frame<'_>, r: Rect, points: &[(usize, Point)]) {
        let node = &self.data.nodes[self.root];
        let overview = Rect::new(r.x, r.bottom() - 7, r.width, 7);
        let info = Rect::new(r.x, r.y, r.width, r.height - 7);
        map_panel(f, info, "Inspector", CYAN, false);
        let x = r.x + 2;
        let width = r.width - 4;
        line(f, x, r.y + 1, width, &node.service_id, CYAN);
        line(
            f,
            x,
            r.y + 2,
            width,
            &format!("{} · {}", node.role, node.presence),
            DIM,
        );
        let (status, color) = if !accessible(node) {
            ("Unavailable", RED)
        } else if self.cycles[self.root] {
            ("↻ In cycle", AMBER)
        } else {
            ("◇ Available", DIM)
        };
        line(f, x, r.y + 3, width, status, color);
        line(f, x, r.y + 4, width, "CPU —    RAM — (unreported)", DIM);
        line(f, x, r.y + 5, width, "Health: unreported", DIM);
        let mut y = r.y + 7;
        for (links, arrow, color) in [(&self.links[0], "←", LAV), (&self.links[1], "→", GREEN)]
        {
            let cap = info.height.saturating_sub(10) / 2;
            line(
                f,
                x,
                y,
                width,
                &format!(
                    "{arrow} {} {}",
                    links.len(),
                    if arrow == "←" {
                        "requires"
                    } else if self.impact {
                        "stop impact"
                    } else {
                        "direct consumers"
                    }
                ),
                color,
            );
            for (j, l) in links
                .iter()
                .take(usize::from(cap.saturating_sub(1)))
                .enumerate()
            {
                let row = y + 1 + j as u16;
                let target = &self.data.nodes[l.id];
                let e = &self.data.edges[l.edge];
                let (badge, c) = if l.hops > 1 {
                    ("┄", LAV)
                } else if e.state == "blocked" {
                    ("×", RED)
                } else if e.state == "unknown" {
                    ("?", AMBER)
                } else {
                    ("·", GREEN)
                };
                line(f, x, row, 1, badge, c);
                line(f, x + 2, row, width - 2, &target.service_id, INK);
                self.hits
                    .push((Rect::new(x, row, width, 1), Hit::Center(l.id)));
            }
            y += cap;
        }
        if self.can_open() && node.role == "service" {
            let y = info.bottom().saturating_sub(2);
            let restart = button(f, x, y, " r Restart ", false);
            let stop = button(f, restart.right() + 1, y, " x Stop ", false);
            self.hits.push((restart, Hit::Command(KeyCode::Char('r'))));
            self.hits.push((stop, Hit::Command(KeyCode::Char('x'))));
        }
        map_panel(f, overview, "Viewport", DIM, false);
        for &(i, p) in points {
            let x = overview.x + (14 + 3 * p.0) as u16;
            let y = overview.y + (3 + p.1) as u16;
            line(
                f,
                x,
                y,
                1,
                if i == self.root { "◆" } else { "▪" },
                if i == self.root { CYAN } else { DIM },
            );
            self.hits.push((Rect::new(x - 1, y, 3, 1), Hit::Center(i)));
        }
    }
}

fn wire(f: &mut Frame<'_>, bounds: Rect, a: Point, b: Point, w: i32, h: i32, color: Color) {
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
            cell.set_symbol(glyph).set_fg(color);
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
        .border_style(Style::new().fg(if active { accent } else { LINE }))
        .bg(if active { FOCUS } else { PANEL });
    if !title.is_empty() {
        block = block.title(format!(" {title} ").fg(accent));
    }
    f.render_widget(block, r);
}
