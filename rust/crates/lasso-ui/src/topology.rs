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
    zoom_percent: i32,
    pointer: Option<Point>,
    drag: Option<Point>,
    node_drag: Option<(usize, Point, Point)>,
    offsets: HashMap<String, Point>,
    positions: Vec<(usize, Point)>,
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
        self.offsets
            .retain(|id, _| new.nodes.iter().any(|n| n.service_id == *id));
        if !old
            .nodes
            .iter()
            .map(|n| &n.service_id)
            .eq(new.nodes.iter().map(|n| &n.service_id))
        {
            let offsets = std::mem::take(&mut self.offsets);
            self.reset();
            self.offsets = offsets;
        }
        self.drag = None;
        self.node_drag = None;
    }
    pub(super) fn reveal(&mut self, old: usize, id: usize) {
        if old == id {
            return;
        }
        if old / PAGE != id / PAGE {
            let offsets = std::mem::take(&mut self.offsets);
            self.reset();
            self.offsets = offsets;
        } else if let Some(&(_, p)) = self.positions.iter().find(|(i, _)| *i == id) {
            let mid = center(self.canvas);
            if !inside(self.canvas, p) {
                self.pan.0 += mid.0 - p.0;
                self.pan.1 += mid.1 - p.1;
            }
        }
    }
    fn zoom_value(&self) -> i32 {
        if self.zoom_percent == 0 {
            100
        } else {
            self.zoom_percent
        }
    }
    fn zoom(&mut self, step: i32, at: Point) {
        let prev = self.zoom_value();
        let next = (prev + step * 25).clamp(10, 250);
        self.zoom_percent = next;
        let scale = |n: i32, offset: i32, mid: i32| {
            n - mid
                + ((f64::from(offset + mid - n) * f64::from(next)) / f64::from(prev)).round() as i32
        };
        let mid = center(self.canvas);
        self.pan = (
            scale(at.0, self.pan.0, mid.0),
            scale(at.1, self.pan.1, mid.1),
        );
        self.clamp();
    }
    fn fit(&mut self) {
        let area = self.canvas;
        let mid = center(area);
        let old = self.zoom_value();
        let unproject = |p: Point| {
            (
                mid.0
                    + (f64::from(p.0 - mid.0 - self.pan.0) * 100. / f64::from(old)).round() as i32,
                mid.1
                    + (f64::from(p.1 - mid.1 - self.pan.1) * 100. / f64::from(old)).round() as i32,
            )
        };
        let mut lo = mid;
        let mut hi = mid;
        for &(_, p) in &self.positions {
            let p = unproject(p);
            lo = (lo.0.min(p.0), lo.1.min(p.1));
            hi = (hi.0.max(p.0), hi.1.max(p.1));
        }
        let width = (i32::from(area.width) / 4 - 6).clamp(14, 31);
        let height = ((i32::from(area.height) - 4) / 4).clamp(3, 8);
        let zx = 100 * (i32::from(area.width) - width - 1) / (hi.0 - lo.0).max(1);
        let zy = 100 * (i32::from(area.height) - height) / (hi.1 - lo.1).max(1);
        let zoom = zx.min(zy).clamp(1, 100);
        self.zoom_percent = zoom;
        self.pan = (
            ((f64::from(mid.0 - (lo.0 + hi.0) / 2) * f64::from(zoom)) / 100.).round() as i32,
            ((f64::from(mid.1 - (lo.1 + hi.1) / 2) * f64::from(zoom)) / 100.).round() as i32,
        );
        self.drag = None;
        self.node_drag = None;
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
            self.map.pointer = Some(p);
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
                    self.map.node_drag = None;
                    match pointer(&event, &self.hits) {
                        Some(Hit::Command(k)) => cmd = Some(k),
                        Some(Hit::Open) if self.can_open() => {
                            return self.selected().map(str::to_owned);
                        }
                        Some(Hit::Center(i)) => {
                            let offset = self
                                .map
                                .offsets
                                .get(&self.data.nodes[i].service_id)
                                .copied()
                                .unwrap_or_default();
                            self.center(i);
                            if inside {
                                self.map.node_drag = Some((i, p, offset));
                            }
                            return None;
                        }
                        None if inside => self.map.drag = Some(p),
                        _ => return None,
                    }
                }
                MouseEventKind::Drag(MouseButton::Left) => {
                    if let Some((i, start, offset)) = self.map.node_drag {
                        let zoom = self.map.zoom_value();
                        let scaled =
                            |v: i32| (f64::from(v) * 100. / f64::from(zoom)).round() as i32;
                        self.map.offsets.insert(
                            self.data.nodes[i].service_id.clone(),
                            (
                                offset.0 + scaled(p.0 - start.0),
                                offset.1 + scaled(p.1 - start.1),
                            ),
                        );
                    } else if let Some(last) = self.map.drag {
                        self.map.pan.0 += p.0 - last.0;
                        self.map.pan.1 += p.1 - last.1;
                        self.map.drag = Some(p);
                        self.map.clamp();
                    }
                }
                MouseEventKind::Up(_) => {
                    self.map.drag = None;
                    self.map.node_drag = None;
                }
                MouseEventKind::Moved => return None,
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
            Char('f') => self.map.fit(),
            Char('0') => self.map.reset(),
            Char('H') => self.map.pan.0 += 5,
            Char('L') => self.map.pan.0 -= 5,
            Char('K') => self.map.pan.1 += 2,
            Char('J') => self.map.pan.1 -= 2,
            Left | Right | Up | Down => {
                if let Some(&(_, start)) = self.map.positions.iter().find(|(i, _)| *i == self.root)
                {
                    let direction = match cmd {
                        Some(Left) => (-1, 0),
                        Some(Right) => (1, 0),
                        Some(Up) => (0, -1),
                        _ => (0, 1),
                    };
                    if let Some((id, _)) = self
                        .map
                        .positions
                        .iter()
                        .filter(|(i, p)| {
                            *i != self.root
                                && if direction.0 != 0 {
                                    (p.0 - start.0) * direction.0 > 0
                                } else {
                                    (p.1 - start.1) * direction.1 > 0
                                }
                        })
                        .min_by_key(|(_, p)| {
                            let dx = (p.0 - start.0).abs();
                            let dy = (p.1 - start.1).abs();
                            (
                                if direction.0 != 0 {
                                    dy * 3 + dx
                                } else {
                                    dx * 3 + dy
                                },
                                dx * dx + dy * dy,
                            )
                        })
                    {
                        self.center(*id);
                    }
                }
            }
            Char('[') => self.center((self.root + n - 1) % n),
            Char(']') => self.center((self.root + 1) % n),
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
        let page = self.root / PAGE;
        let range = page * PAGE..((page + 1) * PAGE).min(n);
        let large = n > PAGE;
        let title = if large {
            format!("Topology · {}–{} of {n}", range.start + 1, range.end)
        } else {
            format!("Topology  ·  {n} nodes")
        };
        map_panel(f, frame, &title, CYAN, false);
        let body = Rect::new(
            frame.x + 1,
            frame.y + 1 + u16::from(large),
            frame.width - 2,
            frame.height - 3 - u16::from(large),
        );
        f.buffer_mut().set_style(body, Style::new().bg(BG));
        if large {
            line(
                f,
                body.x,
                body.y - 1,
                body.width,
                &format!(
                    " ‹  Page {} / {}  ›   PgUp / PgDn",
                    page + 1,
                    n.div_ceil(PAGE)
                ),
                DIM,
            );
            self.hits.push((
                Rect::new(body.x, body.y - 1, 3, 1),
                Hit::Command(KeyCode::PageUp),
            ));
            self.hits.push((
                Rect::new(body.x + 18, body.y - 1, 3, 1),
                Hit::Command(KeyCode::PageDown),
            ));
        }
        let points = slots(self, range.clone());
        self.map.visible.clear();
        self.map.canvas = body;
        let pan = self.map.pan;
        let mid = center(body);
        let zoom = self.map.zoom_value();
        let natural_w = (i32::from(body.width) / 4 - 6).clamp(14, 31);
        let natural_h = ((i32::from(body.height) - 4) / 4).clamp(3, 8);
        let card_w = (natural_w * zoom.min(100) / 100).max(2);
        let card_h = (natural_h * zoom.min(100) / 100).max(1);
        let shift = |axis: usize| {
            let values = points.iter().map(|(_, p)| {
                if axis == 0 {
                    (p.0 + 3) / 2
                } else {
                    (p.1 + 3) / 2
                }
            });
            let total = values.clone().min().unwrap_or(0) + values.max().unwrap_or(0);
            (3 - total)
                * if axis == 0 {
                    i32::from(body.width) - natural_w - 2
                } else {
                    i32::from(body.height) - natural_h
                }
                / 6
        };
        let positions = points
            .iter()
            .map(|&(i, p)| {
                let local = if points.len() == 1 {
                    (0, 0)
                } else {
                    (
                        natural_w / 2
                            + 1
                            + (((p.0 + 3) / 2) * (i32::from(body.width) - natural_w - 2) + 1) / 3
                            - i32::from(body.width) / 2
                            + shift(0),
                        natural_h / 2
                            + (((p.1 + 3) / 2) * (i32::from(body.height) - natural_h) + 1) / 3
                            - i32::from(body.height) / 2
                            + shift(1),
                    )
                };
                let offset = self
                    .map
                    .offsets
                    .get(&self.data.nodes[i].service_id)
                    .copied()
                    .unwrap_or_default();
                (
                    i,
                    (
                        mid.0
                            + ((local.0 + offset.0) as f64 * f64::from(zoom) / 100.).round() as i32
                            + pan.0,
                        mid.1
                            + ((local.1 + offset.1) as f64 * f64::from(zoom) / 100.).round() as i32
                            + pan.1,
                    ),
                )
            })
            .collect::<Vec<_>>();
        self.map.positions = positions.clone();
        let mut x = frame.right().saturating_sub(38).max(frame.x + 1);
        for (label, key, color, gap) in [
            (
                (if self.impact { " Impact " } else { " Direct " }).to_owned(),
                KeyCode::Char('i'),
                CYAN,
                1,
            ),
            (" − ".into(), KeyCode::Char('-'), INK, 0),
            (format!(" {zoom:3}% "), KeyCode::Null, INK, 0),
            (" + ".into(), KeyCode::Char('+'), INK, 1),
            (" Fit ".into(), KeyCode::Char('f'), CYAN, 1),
            (" Reset ".into(), KeyCode::Char('0'), DIM, 0),
        ] {
            let w = label.chars().count() as u16;
            if x + w > frame.right() {
                break;
            }
            f.render_widget(
                Paragraph::new(label).fg(color).bg(PANEL),
                Rect::new(x, frame.y, w, 1),
            );
            if key != KeyCode::Null {
                self.hits
                    .push((Rect::new(x, frame.y, w, 1), Hit::Command(key)));
            }
            x += w + gap;
        }
        for y in (body.y + 1..body.bottom()).step_by(3) {
            for x in (body.x + 2..body.right()).step_by(6) {
                f.buffer_mut()[(x, y)].set_symbol("·").set_fg(LINE);
            }
        }
        if let Some(&(_, p)) = positions.iter().find(|(i, _)| *i == self.root) {
            let origin = (p.0 - card_w / 2, p.1 - card_h / 2);
            for y in origin.1 - 1..=origin.1 + card_h {
                for x in origin.0 - 2..=origin.0 + card_w + 1 {
                    if inside(body, (x, y)) {
                        f.buffer_mut()[(x as u16, y as u16)].set_bg(blend(
                            BG,
                            CYAN,
                            if x == origin.0 - 2 || x == origin.0 + card_w + 1 {
                                6
                            } else {
                                14
                            },
                        ));
                    }
                }
            }
        }
        self.lab_wires(f, body, &positions, (card_w, card_h));
        let selected = self.root;
        for &(i, p) in positions
            .iter()
            .filter(|(i, _)| *i != selected)
            .chain(positions.iter().filter(|(i, _)| *i == selected))
        {
            self.lab_card(f, body, i, p, (card_w, card_h));
        }
        self.map.visible = positions
            .iter()
            .filter(|(_, p)| inside(body, *p))
            .map(|(i, _)| *i)
            .collect();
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
        let cycles = self.cycles.iter().filter(|&&v| v).count();
        let external = self
            .data
            .edges
            .iter()
            .filter(|e| {
                let from = self
                    .data
                    .nodes
                    .iter()
                    .position(|n| n.service_id == e.from_service_id);
                let to = self
                    .data
                    .nodes
                    .iter()
                    .position(|n| n.service_id == e.to_service_id);
                matches!((from,to),(Some(a),Some(b)) if range.contains(&a)!=range.contains(&b))
            })
            .count();
        let caption = match self.mode {
            _ if large && external > 0 => format!("{external} off-page links"),
            _ if blocked + missing + cycles > 0 => {
                format!("{blocked} blocked · {missing} missing · {cycles} in cycles")
            }
            1 => "Declared ports · static".to_owned(),
            2 => {
                let stage = self.stages()[self.root];
                if stage == 0 {
                    "Unresolved dependency stage".into()
                } else if self.demo_history {
                    format!("Stage {stage} · ? unresolved")
                } else {
                    format!("Derived dependency stage {stage}")
                }
            }
            3 => format!(
                "{} affected · {} off-page",
                self.links[1].len(),
                self.links[1]
                    .iter()
                    .filter(|l| !range.contains(&l.id))
                    .count()
            ),
            4 => "● Ready  ▲ Slow  ○ Stopped".into(),
            _ => "Provider ─▶ Consumer".into(),
        };
        let caption_color = if blocked + missing + cycles > 0 {
            AMBER
        } else {
            match self.mode {
                1 => LAV,
                3 => AMBER,
                4 => GREEN,
                _ => CYAN,
            }
        };
        line(f, frame.x + 2, y, frame.width - 4, &caption, caption_color);
        if frame.width >= 99 && caption.chars().count() <= 30 {
            line(f, frame.x + 33, y, 30, "Drag to move · Wheel to zoom", DIM);
        }
        let x = frame.right().saturating_sub(31);
        line(f, x, y, 9, " e Edges ", CYAN);
        self.hits
            .push((Rect::new(x, y, 9, 1), Hit::Command(KeyCode::Char('e'))));
        let issues = (0..n)
            .filter(|&i| {
                self.cycles[i]
                    || !accessible(&self.data.nodes[i])
                    || self.incoming[i]
                        .iter()
                        .any(|&(_, e)| self.data.edges[e].state != "satisfied")
            })
            .count();
        line(
            f,
            x + 10,
            y,
            frame.right().saturating_sub(x + 10),
            &format!(" w Warnings · {issues} "),
            if issues == 0 { DIM } else { AMBER },
        );
        self.hits.push((
            Rect::new(x + 10, y, frame.right().saturating_sub(x + 10), 1),
            Hit::Command(KeyCode::Char('w')),
        ));
        if rail > 0 {
            self.map_rail(
                f,
                Rect::new(frame.right() + 1, frame.y, rail - 1, frame.height),
                &positions,
                (card_w, card_h),
            );
        } else {
            line(
                f,
                frame.x + 31,
                y,
                frame.width.saturating_sub(33),
                &self.data.nodes[self.root].service_id,
                self.node_mark(self.root).1,
            );
        }
    }
    fn lab_card(&mut self, f: &mut Frame<'_>, area: Rect, i: usize, p: Point, size: Point) {
        let (w, h) = size;
        let origin = (p.0 - w / 2, p.1 - h / 2);
        let selected = i == self.root;
        let requires = self.links[0].iter().any(|l| l.id == i);
        let affected = self.links[1].iter().any(|l| l.id == i);
        let stage = self.stages()[i];
        let c = match self.mode {
            1 => {
                if self.demo_history && self.simulated(i).and_then(|(_, r)| r.cpu) == Some(0.) {
                    RED
                } else if self.simulated(i).and_then(|(_, r)| r.port).is_some() {
                    LAV
                } else {
                    DIM
                }
            }
            2 => [RED, GREEN, CYAN, LAV, AMBER][stage.min(4)],
            4 => self.node_mark(i).1,
            _ if affected => AMBER,
            _ if requires && self.mode != 3 => CYAN,
            _ => LINE,
        };
        let hover = self.map.pointer.is_some_and(|p| {
            inside(area, p)
                && p.0 >= origin.0
                && p.0 < origin.0 + w
                && p.1 >= origin.1
                && p.1 < origin.1 + h
        });
        let accent = if selected {
            CYAN
        } else if hover {
            SKY
        } else if c != LINE {
            c
        } else {
            SLATE
        };
        let muted = self.mode == 3 && !selected && c == LINE;
        let edge = if selected {
            ICE
        } else if hover {
            SKY
        } else if c == LINE {
            blend(LINE, SLATE, 31)
        } else {
            blend(LINE, accent, 69)
        };
        let left = origin.0.max(i32::from(area.x));
        let top = origin.1.max(i32::from(area.y));
        let right = (origin.0 + w).min(i32::from(area.right()));
        let bottom = (origin.1 + h).min(i32::from(area.bottom()));
        if left >= right || top >= bottom {
            return;
        }
        let clip = Rect::new(
            left as u16,
            top as u16,
            (right - left) as u16,
            (bottom - top) as u16,
        );
        for y in top..bottom {
            let fade = if selected {
                25
            } else if hover {
                15
            } else if muted {
                2
            } else {
                8
            };
            let bg = if muted {
                BG
            } else {
                blend(
                    PANEL,
                    accent,
                    if y == origin.1 + 1 {
                        fade + 9
                    } else {
                        fade * (h - (y - origin.1)) as u16 / h as u16
                    },
                )
            };
            for x in left..right {
                f.buffer_mut()[(x as u16, y as u16)].reset();
                f.buffer_mut()[(x as u16, y as u16)].set_bg(bg);
            }
        }
        let id = &self.data.nodes[i].service_id;
        let (symbol, health) = self.node_mark(i);
        let observation = self.simulated(i);
        let name = if self.mode == 2 {
            format!(
                "{} {id}",
                if stage == 0 {
                    "?".into()
                } else {
                    stage.to_string()
                }
            )
        } else {
            id.to_owned()
        };
        let mut tile = Card {
            buf: f.buffer_mut(),
            clip,
            origin,
            width: w,
        };
        if w < 13 || h < 3 {
            tile.print(0, h / 2, symbol, if selected { ICE } else { health });
            tile.print(1, h / 2, &name, if selected { CYAN } else { INK });
        } else {
            let bar = "─".repeat(w as usize - 2);
            tile.print(0, 0, &format!("╭{bar}╮"), edge);
            tile.print(0, h - 1, &format!("╰{bar}╯"), edge);
            for row in 1..h - 1 {
                tile.print(
                    0,
                    row,
                    if selected { "▌" } else { "│" },
                    if selected { CYAN } else { edge },
                );
                tile.print(w - 1, row, "│", edge);
            }
            tile.print(1, 1, symbol, health);
            tile.print(
                3,
                1,
                &name.chars().take(w as usize - 4).collect::<String>(),
                if selected {
                    ICE
                } else if muted {
                    DIM
                } else {
                    INK
                },
            );
            if selected {
                tile.print(2, 0, " ◆ ", CYAN);
            }
            if stage == 0 {
                tile.print(w - 5, 0, " ! ", AMBER);
            }
            if h >= 4 {
                let status = observation.map(|(s, _)| s).unwrap_or(
                    if self.data.nodes[i].presence == "missing" {
                        "missing"
                    } else {
                        "unreported"
                    },
                );
                let port = observation
                    .and_then(|(_, r)| r.port)
                    .map(|p| format!(":{p}"))
                    .or_else(|| (self.mode == 1).then(|| ":—".into()));
                let label = if self.mode == 1 { "Port" } else { status };
                let short = match status {
                    "degraded" | "unhealthy" => "SLOW",
                    "starting" => "INIT",
                    "healthy" => "UP",
                    "stopped" => "OFF",
                    _ => "?",
                };
                tile.print(
                    1,
                    2,
                    if label.len() + port.as_ref().map_or(0, String::len) + 3 <= w as usize {
                        label
                    } else {
                        short
                    },
                    if self.mode == 1 { LAV } else { health },
                );
                if let Some(port) = port {
                    tile.print(w - 1 - port.len() as i32, 2, &port, DIM);
                }
            }
            if h >= 5 {
                match observation {
                    Some(("stopped" | "starting", _)) => tile.print(
                        1,
                        h - 2,
                        if observation.is_some_and(|(s, _)| s == "starting") {
                            "◌ Starting"
                        } else {
                            "┄ Offline"
                        },
                        DIM,
                    ),
                    Some((_, r)) if r.cpu.is_some() => {
                        let cpu = r.cpu.unwrap_or_default();
                        let value = format!("{cpu:.1}%");
                        let width = (w - 4 - value.len() as i32).max(0) as usize;
                        if let Some(points) = self.history.get(id).filter(|p| !p.is_empty()) {
                            let max = points.iter().copied().fold(0.01, f64::max);
                            for k in 0..width {
                                if let Some(v) = points.get(points.len().saturating_sub(width) + k)
                                {
                                    let v = v / max;
                                    let glyph = "▁▂▃▄▅▆▇█"
                                        .chars()
                                        .nth((v * 7.).round().clamp(0., 7.) as usize)
                                        .unwrap_or(' ');
                                    tile.print(
                                        2 + k as i32,
                                        h - 2,
                                        &glyph.to_string(),
                                        blend(
                                            if muted { DIM } else { accent },
                                            ICE,
                                            (v * 35.) as u16,
                                        ),
                                    );
                                }
                            }
                        }
                        tile.print(w - 1 - value.len() as i32, h - 2, &value, INK);
                    }
                    _ => tile.print(1, h - 2, "CPU —", DIM),
                }
            }
            if h >= 6 {
                let memory = observation.and_then(|(_, r)| r.mib);
                let label = memory.map_or_else(|| "RAM —".into(), |m| format!("{m} MiB"));
                let width = (w - 4 - label.len() as i32).max(0);
                for j in 0..width {
                    tile.print(
                        1 + j,
                        3,
                        "▏",
                        if memory
                            .is_some_and(|m| j as u64 * 1200 < (width as u64).saturating_mul(m))
                        {
                            LAV
                        } else {
                            LINE
                        },
                    );
                }
                tile.print(w - 1 - label.len() as i32, 3, &label, DIM);
            }
            if h >= 7 {
                let meta = self.metadata.get(id);
                let label = meta
                    .and_then(|m| m.0)
                    .map(|ms| format!("↑ {}d {}h", ms / 86400000, ms / 3600000 % 24))
                    .unwrap_or_else(|| "—".into());
                tile.print(1, 4, &label, DIM);
                if w >= 22
                    && let Some(version) = meta.and_then(|m| m.1.as_deref())
                {
                    tile.print(
                        w - 9,
                        4,
                        &format!("v{version}").chars().take(8).collect::<String>(),
                        DIM,
                    );
                }
            }
            if h >= 8 {
                tile.print(
                    1,
                    h - 3,
                    if self.demo_history {
                        "CPU · 2s"
                    } else {
                        "CPU"
                    },
                    DIM,
                );
            }
        }
        self.hits.push((clip, Hit::Center(i)));
    }
    fn map_rail(&mut self, f: &mut Frame<'_>, r: Rect, positions: &[(usize, Point)], size: Point) {
        let node = self.data.nodes[self.root].clone();
        map_panel(f, r, "Inspector", DIM, false);
        let x = r.x + 2;
        let width = r.width - 4;
        let mut y = r.y + 1;
        line(f, x, y, width, &format!("{} ↗", node.service_id), CYAN);
        self.hits.push((Rect::new(x, y, width, 1), Hit::Open));
        let observation = self
            .simulation
            .get(&node.service_id)
            .map(|(s, r)| (s.as_str(), r));
        let (status, color) = observation
            .map(|(s, r)| {
                (
                    r.port.map_or_else(|| s.to_owned(), |p| format!("{s} :{p}")),
                    self.node_mark(self.root).1,
                )
            })
            .unwrap_or_else(|| ("Health: unreported".into(), DIM));
        line(f, x, y + 1, width, &status, color);
        if self.stages()[self.root] == 0 {
            let reason = if self.cycles[self.root] {
                "Cycle"
            } else if node.presence == "missing" {
                "Missing"
            } else {
                "Blocked"
            };
            line(f, x, y + 2, width, &format!("! {reason} · w"), AMBER);
            self.hits.push((
                Rect::new(x, y + 2, width, 1),
                Hit::Command(KeyCode::Char('w')),
            ));
        }
        y += 3;
        if r.height >= 24 {
            let cpu = observation
                .and_then(|(_, r)| r.cpu)
                .map_or_else(|| "CPU —".into(), |v| format!("CPU  {v:.1}%"));
            line(f, x, y, width, &cpu, CYAN);
            if r.width >= 24 {
                line(
                    f,
                    r.right() - 9,
                    y,
                    5,
                    if self.demo_history { "2 min" } else { "trend" },
                    DIM,
                );
            }
            y += 1;
            let height = ((r.height - 20) / 3).clamp(2, 7);
            if let Some(points) = self.history.get(&node.service_id).filter(|p| !p.is_empty()) {
                history(f, Rect::new(x, y, width, height), points);
            }
            y += height;
            let memory = observation
                .and_then(|(_, r)| r.mib)
                .map_or_else(|| "RAM  —".into(), |m| format!("RAM  {m} MiB"));
            line(f, x, y, width, &memory, LAV);
            y += 2;
        }
        let requires = self.incoming[self.root]
            .iter()
            .map(|&(id, edge)| Link { id, edge, hops: 1 })
            .collect::<Vec<_>>();
        let mut affected = self.links[1].clone();
        affected.sort_unstable_by_key(|l| l.id);
        for (links, title, color) in [
            (&requires, "REQUIRES", CYAN),
            (
                &affected,
                if self.impact {
                    "STOP IMPACT"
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
            self.hits
                .push((Rect::new(x, y, width, 1), Hit::Command(KeyCode::Char('e'))));
            y += 1;
            for link in links {
                if y >= r.bottom() - 3 {
                    break;
                }
                let target = &self.data.nodes[link.id];
                if r.width >= 26
                    && target.service_id.len() + 14 <= usize::from(r.width)
                    && let Some(port) = self.simulated(link.id).and_then(|(_, row)| row.port)
                {
                    line(f, r.right() - 8, y, 6, &format!(":{port:<5}"), DIM);
                }
                let (symbol, color) = self.node_mark(link.id);
                line(f, x, y, 1, symbol, color);
                line(
                    f,
                    x + 2,
                    y,
                    width - 2,
                    &format!("{} ›", target.service_id),
                    INK,
                );
                self.hits
                    .push((Rect::new(x, y, width, 1), Hit::Center(link.id)));
                y += 1;
            }
            y += 1;
        }
        if y + 7 <= r.bottom() - 3 {
            line(f, x, y, width, "VIEWPORT", DIM);
            let height = (r.bottom() - y - 4).min(9);
            self.footprint(f, Rect::new(x, y + 1, width, height), positions, size);
        }
        if self.can_open() && node.role == "service" {
            let y = r.bottom() - 2;
            match self.simulated(self.root) {
                Some(("starting", _)) => line(f, x, y, width, "Starting…", LAV),
                Some(("stopped", _)) => {
                    line(f, x, y, 9, "[s] Start", GREEN);
                    self.hits
                        .push((Rect::new(x, y, 9, 1), Hit::Command(KeyCode::Char('s'))));
                }
                _ => {
                    line(f, x, y, 8, "Restart", CYAN);
                    line(f, x + 10, y, 5, "Stop", RED);
                    self.hits
                        .push((Rect::new(x, y, 8, 1), Hit::Command(KeyCode::Char('r'))));
                    self.hits
                        .push((Rect::new(x + 10, y, 5, 1), Hit::Command(KeyCode::Char('x'))));
                }
            }
        }
    }
    fn footprint(&mut self, f: &mut Frame<'_>, r: Rect, positions: &[(usize, Point)], size: Point) {
        let area = self.map.canvas;
        let mut lo = (i32::from(area.x), i32::from(area.y));
        let mut hi = (i32::from(area.right()) - 1, i32::from(area.bottom()) - 1);
        for &(_, p) in positions {
            lo = (lo.0.min(p.0 - size.0 / 2), lo.1.min(p.1 - size.1 / 2));
            hi = (hi.0.max(p.0 + size.0 / 2), hi.1.max(p.1 + size.1 / 2));
        }
        let pos = |p: Point| {
            let norm = |v: i32, min: i32, max: i32, n: u16| {
                ((f64::from(v - min) / f64::from((max - min).max(1)))
                    * f64::from(n.saturating_sub(1)))
                .round() as u16
            };
            (
                r.x + norm(p.0, lo.0, hi.0, r.width - 1),
                r.y + norm(p.1, lo.1, hi.1, r.height),
            )
        };
        f.buffer_mut()
            .set_style(r, Style::new().bg(blend(PANEL, SKY, 11)));
        for &(i, p) in positions
            .iter()
            .filter(|(i, _)| *i != self.root)
            .chain(positions.iter().filter(|(i, _)| *i == self.root))
        {
            let (x, y) = pos(p);
            line(
                f,
                x,
                y,
                2,
                if i == self.root { "◆ " } else { "▪▪" },
                if i == self.root {
                    CYAN
                } else {
                    self.node_mark(i).1
                },
            );
            self.hits.push((Rect::new(x, y, 2, 1), Hit::Center(i)));
        }
    }
    fn lab_wires(&self, f: &mut Frame<'_>, area: Rect, positions: &[(usize, Point)], size: Point) {
        let (w, h) = size;
        let mut paths = HashMap::<Point, Wire>::new();
        for &(i, (x, y)) in positions {
            for &(j, e) in &self.out[i] {
                let Some(&(_, (u, v))) = positions.iter().find(|(id, _)| *id == j) else {
                    continue;
                };
                let affected = self.links[1].iter().any(|l| l.id == j)
                    && (i == self.root || self.impact && self.links[1].iter().any(|l| l.id == i));
                let required = self.links[0].iter().any(|l| l.id == i)
                    && (j == self.root || self.impact && self.links[0].iter().any(|l| l.id == j));
                let highlight = affected || required || self.mode != 0;
                if self.mode == 3 && !affected {
                    continue;
                }
                let c = match self.mode {
                    _ if self.data.edges[e].state == "blocked" => RED,
                    1 => {
                        if self.demo_history
                            && [i, j]
                                .iter()
                                .any(|&id| self.simulated(id).and_then(|(_, r)| r.cpu) == Some(0.))
                        {
                            RED
                        } else {
                            LAV
                        }
                    }
                    2 => CYAN,
                    4 => self.node_mark(i).1,
                    _ if affected => AMBER,
                    _ if required => CYAN,
                    _ => SLATE,
                };
                let live = [i, j].iter().all(|&id| {
                    self.simulated(id)
                        .is_some_and(|(s, _)| matches!(s, "healthy" | "degraded" | "unhealthy"))
                });
                let right = x <= u;
                let start = if right {
                    x + (w + 1) / 2
                } else {
                    x - w / 2 - 1
                };
                let end = if right {
                    u - w / 2 - 1
                } else {
                    u + (w + 1) / 2
                };
                let mid = (start + end) / 2;
                let long_jump = self.data.nodes.len() > PAGE && (u - x).abs() > 2 * w;
                let clear_lane = if long_jump {
                    (i32::from(area.y)..i32::from(area.bottom()))
                        .filter(|&row| {
                            positions
                                .iter()
                                .all(|&(_, (_, cy))| row < cy - h / 2 || row >= cy - h / 2 + h)
                        })
                        .min_by_key(|row| (row - (y + v) / 2).abs())
                } else {
                    None
                };
                let (path, arrow) = if let Some(lane) = clear_lane {
                    let step = if right { 1 } else { -1 };
                    (
                        vec![
                            (start, y),
                            (start + step, y),
                            (start + step, lane),
                            (end - step, lane),
                            (end - step, v),
                            (end, v),
                        ],
                        if right { '▶' } else { '◀' },
                    )
                } else if self.data.nodes.len() <= PAGE
                    && self.data.nodes[j].service_id == "traefik"
                    && self.data.nodes[i].service_id == "api"
                    && x - u > 2 * w
                {
                    let lane = y + (h + 1) / 2;
                    (vec![(x - 2, lane), (u, lane)], '▲')
                } else if (u - x).abs() < w + 2 {
                    let b = if y < v {
                        y + (h + 1) / 2
                    } else {
                        y - h / 2 - 1
                    };
                    let t = if y < v {
                        v - h / 2 - 1
                    } else {
                        v + (h + 1) / 2
                    };
                    (
                        vec![(x, b), (x, (b + t) / 2), (u, (b + t) / 2), (u, t)],
                        if y < v { '▼' } else { '▲' },
                    )
                } else if (v - y).abs() > h
                    && matches!(self.data.nodes[j].service_id.as_str(), "api" | "worker")
                {
                    let lane = if v > y {
                        v - h / 2 - 1
                    } else {
                        v + (h + 1) / 2
                    };
                    (
                        vec![(start, y), (mid, y), (mid, lane), (u, lane)],
                        if v > y { '▼' } else { '▲' },
                    )
                } else {
                    (
                        vec![(start, y), (mid, y), (mid, v), (end, v)],
                        if right { '▶' } else { '◀' },
                    )
                };
                let mut distance = 0u64;
                let priority = if highlight { 2 } else { 1 };
                for pair in path.windows(2) {
                    let (mut p, q) = (pair[0], pair[1]);
                    let d = (q.0 - p.0, q.1 - p.1);
                    let step = (d.0.signum(), d.1.signum());
                    let (from, to) = match step {
                        (1, 0) => (2, 8),
                        (-1, 0) => (8, 2),
                        (0, 1) => (4, 1),
                        _ => (1, 4),
                    };
                    while p != q {
                        let next = (p.0 + step.0, p.1 + step.1);
                        for (pos, mask) in [(p, from), (next, to)] {
                            if inside(area, pos) {
                                let cell = paths.entry(pos).or_insert(Wire {
                                    mask: 0,
                                    tint: c,
                                    arrow: None,
                                    pulse: 0,
                                    priority,
                                });
                                cell.mask |= mask;
                                if priority >= cell.priority {
                                    cell.tint = c;
                                    cell.priority = priority;
                                    if live && !self.still {
                                        let trail =
                                            (self.phase % 24 + (j * 11 + i * 7) as u64 + 24
                                                - distance % 24)
                                                % 24;
                                        cell.pulse = cell.pulse.max(match trail {
                                            0 => 100,
                                            1 => 68,
                                            2 => 43,
                                            3 => 22,
                                            _ => 0,
                                        });
                                    }
                                }
                            }
                            if pos == p {
                                distance += if step.0 == 0 { 2 } else { 1 };
                            }
                        }
                        p = next;
                    }
                }
                let endpoint = path[path.len() - 1];
                if inside(area, endpoint) {
                    paths
                        .entry(endpoint)
                        .or_insert(Wire {
                            mask: 0,
                            tint: c,
                            arrow: None,
                            pulse: 0,
                            priority,
                        })
                        .arrow = Some(arrow);
                }
            }
        }
        for ((x, y), wire) in paths {
            let p = wire.pulse;
            let luminance = if wire.priority > 1 { p } else { p / 2 };
            let fg = blend(wire.tint, ICE, luminance);
            let stroke = if p >= 65 {
                " ┃━┗┃┃┏┣━┛━┻┓┫┳╋"
            } else {
                " │─╰││╭├─╯─┴╮┤┬┼"
            };
            let glyph = wire
                .arrow
                .unwrap_or_else(|| stroke.chars().nth(wire.mask).unwrap_or(' '));
            let cell = &mut f.buffer_mut()[(x as u16, y as u16)];
            cell.set_char(glyph).set_fg(fg);
            if p > 0 {
                cell.set_bg(blend(BG, wire.tint, luminance / 3));
            }
        }
    }
}
#[derive(Clone, Copy)]
struct Wire {
    mask: usize,
    tint: Color,
    arrow: Option<char>,
    pulse: u16,
    priority: u8,
}
const ICE: Color = Color::Rgb(223, 255, 253);
const SLATE: Color = Color::Rgb(92, 127, 160);
const SKY: Color = Color::Rgb(99, 184, 255);
fn blend(from: Color, to: Color, amount: u16) -> Color {
    let (Color::Rgb(r, g, b), Color::Rgb(x, y, z)) = (from, to) else {
        return to;
    };
    let amount = amount.min(100);
    let mix = |a: u8, b: u8| ((u16::from(a) * (100 - amount) + u16::from(b) * amount) / 100) as u8;
    Color::Rgb(mix(r, x), mix(g, y), mix(b, z))
}
fn inside(r: Rect, p: Point) -> bool {
    p.0 >= i32::from(r.x)
        && p.0 < i32::from(r.right())
        && p.1 >= i32::from(r.y)
        && p.1 < i32::from(r.bottom())
}
struct Card<'a> {
    buf: &'a mut Buffer,
    clip: Rect,
    origin: Point,
    width: i32,
}
impl Card<'_> {
    fn print(&mut self, dx: i32, dy: i32, s: &str, color: Color) {
        for (j, ch) in s.chars().enumerate() {
            let p = (self.origin.0 + dx + j as i32, self.origin.1 + dy);
            if dx + (j as i32) < self.width && inside(self.clip, p) {
                self.buf[(p.0 as u16, p.1 as u16)]
                    .set_char(ch)
                    .set_fg(color);
            }
        }
    }
}
fn history(f: &mut Frame<'_>, r: Rect, points: &[f64]) {
    let max = points.iter().copied().fold(0.01, f64::max);
    for x in 0..r.width {
        let i = usize::from(x) * points.len() / usize::from(r.width);
        let end = (usize::from(x + 1) * points.len() / usize::from(r.width))
            .max(i + 1)
            .min(points.len());
        let avg = points[i..end].iter().sum::<f64>() / (end - i).max(1) as f64;
        let level = (avg / max * f64::from(r.height) * 8.).round() as u16;
        for y in 0..r.height {
            let n = level.saturating_sub(y * 8).min(8);
            let c = blend(SKY, CYAN, 100 * y / r.height);
            f.buffer_mut()[(r.x + x, r.bottom() - 1 - y)]
                .set_char(" ▁▂▃▄▅▆▇█".chars().nth(usize::from(n)).unwrap_or(' '))
                .set_bg(BG)
                .set_fg(if n == 8 {
                    blend(BG, c, 45 + 45 * y / r.height)
                } else {
                    CYAN
                });
        }
    }
}
fn map_panel(f: &mut Frame<'_>, r: Rect, title: &str, accent: Color, _active: bool) {
    let mut block = Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(LINE)
        .bg(PANEL);
    if !title.is_empty() {
        block = block.title(format!(" {title} ").fg(accent));
    }
    f.render_widget(block, r);
}
