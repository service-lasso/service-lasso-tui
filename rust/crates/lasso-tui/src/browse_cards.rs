//! Rust Lab card geometry projected only from the currently admitted records.
use super::*;

impl Browse {
    fn card(&self, f: &mut Frame, r: Rect, pos: usize) -> Color {
        let bg = if pos == self.cursor {
            if self.section == 5 {
                Color::Rgb(17, 39, 49)
            } else {
                FOCUS
            }
        } else {
            PANEL
        };
        f.render_widget(
            Block::bordered()
                .border_type(BorderType::Rounded)
                .border_style(if pos == self.cursor { CYAN } else { LINE })
                .bg(bg),
            r,
        );
        bg
    }
    fn card_read(&mut self, f: &mut Frame, r: Rect, pos: usize, bg: Color) {
        let label = " Read details › ";
        let width = (Line::raw(label).width() as u16).min(r.width.saturating_sub(4));
        let hit = Rect::new(
            r.right().saturating_sub(width + 2),
            r.bottom() - 2,
            width,
            1,
        );
        text(
            f,
            hit.x,
            hit.y,
            width,
            label,
            if pos == self.cursor { BG } else { CYAN },
            if pos == self.cursor { CYAN } else { bg },
        );
        self.reads.push((hit, pos));
    }
    fn empty_cards(&self, f: &mut Frame, r: Rect) {
        text(
            f,
            r.x + 2,
            r.y + 2,
            r.width.saturating_sub(4),
            if self.filter.is_empty() {
                "No records reported"
            } else {
                "No matches · Esc clears filter"
            },
            AMBER,
            PANEL,
        );
    }
    pub(super) fn draw_catalog(&mut self, f: &mut Frame, r: Rect) {
        if r.width < 20 || r.height < 8 {
            return;
        }
        let cols = ((r.width + 1) / 38).clamp(2, 6);
        self.cols = usize::from(cols);
        let available = r.height.saturating_sub(1);
        let row_count = ((available + 1) / if available >= 26 { 9 } else { 7 }).max(1);
        let height = ((available + 1) / row_count - 1).clamp(5, 8);
        let capacity = usize::from(cols * row_count);
        let selected_row = self.cursor / self.cols;
        let first_row = selected_row.saturating_sub(usize::from(row_count) - 1);
        let start = first_row * self.cols;
        let end = (start + capacity).min(self.visible.len());
        text(
            f,
            r.x + 1,
            r.y,
            r.width.saturating_sub(2),
            &format!(
                "{} · {}–{} of {}",
                self.title(),
                if end == 0 { 0 } else { start + 1 },
                end,
                self.visible.len()
            ),
            INK,
            BG,
        );
        if self.visible.is_empty() {
            self.empty_cards(f, r);
            return;
        }

        for pos in start..end {
            let n = pos - start;
            let card = Rect::new(
                r.x + (n % self.cols) as u16 * (r.width + 1) / cols,
                r.y + 1 + (n / self.cols) as u16 * (height + 1),
                ((n % self.cols) as u16 + 1) * (r.width + 1) / cols
                    - (n % self.cols) as u16 * (r.width + 1) / cols
                    - 1,
                height,
            );
            if card.bottom() > r.bottom() {
                break;
            }
            let row = self.rows[self.visible[pos]].clone();
            let bg = self.card(f, card, pos);
            icons::draw(
                f,
                card.x + 2,
                card.y + 1 + height.saturating_sub(6) / 2,
                &row.name,
                bg,
            );
            let x = card.x + 12;
            let w = card.width.saturating_sub(14);
            text(f, x, card.y + 1, w, &clipped(&row.name, w), INK, bg);
            f.buffer_mut()
                .set_style(Rect::new(x, card.y + 1, w, 1), Style::default().bold());
            let detail = self.detail(&row);
            let purpose =
                field(&row, "purpose").unwrap_or_else(|| detail.lines().next().unwrap_or(""));
            text(f, x, card.y + 2, w, &clipped(purpose, w), DIM, bg);
            text(
                f,
                x,
                card.y + 3,
                w,
                &clipped(primary(&row), w),
                icons::accent(&row.name),
                bg,
            );
            if height >= 7 {
                text(
                    f,
                    x,
                    card.y + 4,
                    w,
                    &clipped(&format!("{} {}", mark(&row.state), row.state), w),
                    tone(&row.state),
                    bg,
                );
            } else {
                text(
                    f,
                    x,
                    card.y,
                    w,
                    &clipped(&format!(" {} {} ", mark(&row.state), row.state), w),
                    tone(&row.state),
                    bg,
                );
            }
            self.card_read(f, card, pos, bg);
            self.hits.push((card, pos));
        }
    }
    pub(super) fn draw_infrastructure(&mut self, f: &mut Frame, r: Rect) {
        if r.width < 35 || r.height < 8 {
            return;
        }
        let left = (r.width * 63 / 100).max(20).min(r.width.saturating_sub(15));
        let list = Rect::new(r.x, r.y, left, r.height);
        let inspector = Rect::new(list.right() + 1, list.y, r.width - left - 1, list.height);
        self.inspector = inspector;
        go_box(f, inspector, "Inspector", LINE);
        text(
            f,
            list.x + 1,
            list.y,
            list.width.saturating_sub(2),
            &format!("{} · {}", self.title(), self.visible.len()),
            CYAN,
            BG,
        );
        if self.visible.is_empty() {
            self.empty_cards(f, list);
            return;
        }
        let available = list.height.saturating_sub(2);
        let height = (available / self.visible.len().max(1) as u16).clamp(
            4,
            if self.page() == BrowsePage::Network {
                6
            } else {
                5
            },
        );
        let capacity = usize::from(available / height).max(1);
        let start = self
            .cursor
            .saturating_sub(capacity - 1)
            .min(self.visible.len().saturating_sub(capacity));
        let gap = u16::from(
            available >= (height + 1) * self.visible.len() as u16 && self.visible.len() > 1,
        );
        for (n, pos) in (start..self.visible.len()).take(capacity).enumerate() {
            let card = Rect::new(
                list.x,
                list.y + 1 + n as u16 * (height + gap),
                list.width,
                height,
            );
            if card.bottom() > list.bottom() {
                break;
            }
            let row = self.rows[self.visible[pos]].clone();
            let bg = self.card(f, card, pos);
            let x = card.x + 2;
            let w = card.width - 4;
            let status = format!("{} {}", mark(&row.state), row.state);
            let sw = (Line::raw(&status).width() as u16).min(w / 2);
            text(
                f,
                x,
                card.y + 1,
                w.saturating_sub(sw + 1),
                &clipped(&row.name, w.saturating_sub(sw + 1)),
                if pos == self.cursor { CYAN } else { INK },
                bg,
            );
            text(
                f,
                x + w - sw,
                card.y + 1,
                sw,
                &clipped(&status, sw),
                tone(&row.state),
                bg,
            );
            text(f, x, card.y + 2, w, &clipped(primary(&row), w), LAV, bg);
            if height >= 5 {
                let detail = self.detail(&row);
                text(
                    f,
                    x,
                    card.y + 3,
                    w,
                    &clipped(detail.lines().next().unwrap_or(""), w),
                    DIM,
                    bg,
                );
            }
            self.hits.push((card, pos));
        }
        self.draw_inspector(f, inspector);
        text(
            f,
            list.x + 2,
            list.bottom() - 1,
            list.width.saturating_sub(4),
            &format!(
                "{} / {}     {}–{} visible",
                self.cursor + 1,
                self.visible.len(),
                start + 1,
                (start + capacity).min(self.visible.len())
            ),
            DIM,
            BG,
        );
    }
}
fn mark(state: &str) -> &'static str {
    match state.to_ascii_lowercase().as_str() {
        "stopped" | "off" | "disabled" | "closed" => "○",
        "offline" | "error" | "failed" => "×",
        "degraded" | "expiring" | "warning" => "▲",
        "available" => "+",
        "installed" | "registered" | "current" => "✓",
        _ => "●",
    }
}
