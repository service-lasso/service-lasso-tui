//! Eight logical pixels per side, with two vertical pixels per terminal cell.
//! The silhouettes are independent of icon fonts and emoji width conventions.
use ratatui::{Frame, style::Color};

struct Icon {
    palette: [u32; 4], // core, shadow, light, accent detail
    pixels: [&'static [u8; 8]; 8],
}

fn icon(id: &str) -> Icon {
    let (palette, pixels) = match id.trim_start_matches('@').trim_start_matches("lasso-") {
        // One incoming route fans out to three backends.
        "traefik" => (
            [0x44ddf2, 0x28789a, 0xb0faff, 0x6ce4ab],
            [
                b"...LL...",
                b"...XX...",
                b"...ss...",
                b".XXXXXX.",
                b".X.ss.X.",
                b".X.ss.X.",
                b"LL.DD.LL",
                b"XX.XX.XX",
            ],
        ),
        "web" => (
            [0x68baff, 0x265486, 0xb1e3ff, 0xffc768],
            [
                b"........",
                b"XXXXXXXX",
                b"sDLsssss",
                b"L......X",
                b"L.XXX..X",
                b"L.ss...X",
                b"XXXXXXXX",
                b"........",
            ],
        ),
        "api" | "node" => (
            [0x48ead4, 0x248d98, 0xb0fff5, 0xf6d67b],
            [
                b".....D..",
                b"....D...",
                b"..L.DL..",
                b".X..D.X.",
                b"X..D...X",
                b".X.D..X.",
                b"..sD.s..",
                b"..D.....",
            ],
        ),
        "worker" | "zen-bre" => (
            [0xa598ff, 0x6055a8, 0xd9d4ff, 0x6dbafa],
            [
                b"...LL...",
                b".L.XX.L.",
                b".LXXXXX.",
                b"LXX..XXX",
                b"XXX..XXs",
                b".XXXXss.",
                b".X.Xs.s.",
                b"...ss...",
            ],
        ),
        "auth" | "keycloak" => (
            [0xffc65d, 0xba7025, 0xffe9a9, 0x98becf],
            [
                b"...DD...",
                b"..D..D..",
                b"..D..D..",
                b".LLLLLL.",
                b".LXX.XX.",
                b".LXX.XX.",
                b".XXXXXX.",
                b".ssssss.",
            ],
        ),
        "scheduler" | "dagu" => (
            [0x6cd7ff, 0x367baf, 0xccefff, 0xffbf5f],
            [
                b"..LLLL..",
                b".L....X.",
                b"L..D...X",
                b"X..D...X",
                b"X..DDD.X",
                b"X......s",
                b".X....s.",
                b"..XXss..",
            ],
        ),
        "postgres" => (
            [0x65b6fa, 0x2b619e, 0xb4e3ff, 0x5389cd],
            [
                b".LLLLLL.",
                b"LXXXXXXL",
                b"XDDDDDDs",
                b"sXXXXXXs",
                b"Xsssssss",
                b"XDDDDDDs",
                b"XXXXXXXX",
                b".ssssss.",
            ],
        ),
        "redis" => (
            [0xff6064, 0xab2542, 0xffbdb1, 0xffdf97],
            [
                b"...XX...",
                b".XLXXDX.",
                b"XXXLLXXX",
                b".sXXXXs.",
                b"XXssssXX",
                b".sXXXXs.",
                b"XXssssXX",
                b"...XX...",
            ],
        ),
        "mongo" => (
            [0x56df8c, 0x238154, 0xacf7a1, 0xc6d498],
            [
                b"...X....",
                b"..LXs...",
                b".LLXXs..",
                b".LXDXss.",
                b".XXDXss.",
                b"..XDss..",
                b"...Ds...",
                b"...D....",
            ],
        ),
        "nats" | "python" => (
            [0x53d9ff, 0x467abf, 0xd3f7ff, 0x65e995],
            [
                b"......LL",
                b"....LLXX",
                b"..LLXXsX",
                b"LLXXssX.",
                b"..ssDXX.",
                b"..s.sXX.",
                b"..s..s..",
                b"........",
            ],
        ),
        "collector" => (
            [0x56cbd9, 0x277d8c, 0xa2efff, 0xffc769],
            [
                b".D..D.D.",
                b"..D..D..",
                b"LLLLLLLL",
                b".LXXXXs.",
                b"..LXXs..",
                b"...Xs...",
                b"...Xs...",
                b"...D....",
            ],
        ),
        "grafana" | "openobserve" => (
            [0xff9b41, 0xf35b28, 0xffdc67, 0xffefd0],
            [
                b"..LLLX..",
                b".LL..XX.",
                b"L..XX.XX",
                b"X.X..s.X",
                b"X.s.Ds.s",
                b".s.ss..s",
                b".ss...s.",
                b"...sss..",
            ],
        ),
        "prometheus" => (
            [0xff7951, 0xc23c35, 0xffdd80, 0xffaf50],
            [
                b"....X...",
                b"..X.XD..",
                b".XXDXXX.",
                b".XDLLDX.",
                b".sDLLDs.",
                b"XXXXXXXX",
                b"..ssss..",
                b"...ss...",
            ],
        ),
        "minio" | "secretsbroker" => (
            [0xff6088, 0xab2852, 0xffaaba, 0xe43d6f],
            [
                b"...LL...",
                b".LLLLLL.",
                b"XXLLLLDD",
                b"XXXXDDDs",
                b"XXLXDDDs",
                b"XXXXDDDs",
                b".XXXDDs.",
                b"...Xs...",
            ],
        ),
        "pgadmin" | "pgadmin4" => (
            [0x72b6f6, 0x41698d, 0xb8e8ff, 0x66e1c2],
            [
                b"LLLLLLLL",
                b"X......X",
                b"X....D.X",
                b"X..X.D.X",
                b"XD.X.D.X",
                b"XXXXXXXX",
                b"...ss...",
                b"..XXXX..",
            ],
        ),
        "meilisearch" => (
            [0xd499ff, 0x895ec2, 0xf5d9ff, 0xff77b8],
            [
                b".LLLL...",
                b"L....X..",
                b"L.D..X..",
                b"X....X..",
                b"X....X..",
                b".XXXXs..",
                b".....DD.",
                b"......DD",
            ],
        ),
        "loki" => (
            [0xffab50, 0xf66353, 0xffda64, 0xa887fb],
            [
                b".....LLL",
                b"..LLLL..",
                b".....XXX",
                b"..XXXX..",
                b"....ssss",
                b".ssss...",
                b"...DDDD.",
                b"DDD.....",
            ],
        ),
        "mailpit" => (
            [0x4fdcd6, 0x227d91, 0xc0fbff, 0xffbd64],
            [
                b"........",
                b"LLLLLLLL",
                b"XLssssLX",
                b"XsLssLsX",
                b"XssDDssX",
                b"XsXXXXsX",
                b"XXXXXXXX",
                b"........",
            ],
        ),
        _ => (
            [0x95b7ca, 0x59748b, 0xc7deef, 0x6be5db],
            [
                b"..LLLL..",
                b".X....X.",
                b"X..DD..X",
                b"X...D..X",
                b"X..D...X",
                b"X......X",
                b".X.D..X.",
                b"..ssss..",
            ],
        ),
    };
    Icon { palette, pixels }
}

fn rgb(p: u32) -> Color {
    Color::Rgb((p >> 16) as u8, (p >> 8) as u8, p as u8)
}

pub fn accent(id: &str) -> Color {
    rgb(icon(id).palette[0])
}

pub fn draw(f: &mut Frame, x: u16, y: u16, id: &str, bg: Color) {
    let sprite = icon(id);
    let [core, shade, light, detail] = sprite.palette.map(rgb);
    let color = |bit| match bit {
        b'X' => core,
        b's' => shade,
        b'L' => light,
        b'D' => detail,
        _ => bg,
    };
    let buf = f.buffer_mut();
    for (row, [upper, lower]) in sprite.pixels.as_chunks::<2>().0.iter().enumerate() {
        for (col, (&u, &l)) in upper.iter().zip(lower.iter()).enumerate() {
            let pos = (x.saturating_add(col as u16), y.saturating_add(row as u16));
            let Some(cell) = buf.cell_mut(pos) else {
                continue;
            };
            let top = color(u);
            let bottom = color(l);
            let (glyph, fg, back) = match (top, bottom) {
                (t, b) if t == bg && b == bg => (' ', core, bg),
                (t, b) if t == b => ('█', t, bg),
                (t, b) if t == bg => ('▄', b, bg),
                (t, b) => ('▀', t, b),
            };
            cell.set_char(glyph).set_fg(fg).set_bg(back);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ratatui::{Terminal, backend::TestBackend};
    #[test]
    fn icons_fit_in_eight_by_four_and_clip_at_terminal_edges() {
        let mut t = Terminal::new(TestBackend::new(10, 6)).unwrap();
        let bg = Color::Rgb(22, 40, 56);
        t.draw(|f| draw(f, 1, 1, "auth", bg)).unwrap();
        let b = t.backend().buffer();
        for y in 0..6 {
            for x in 0..10 {
                let c = &b[(x, y)];
                if (1..9).contains(&x) && (1..5).contains(&y) {
                    assert_ne!(c.bg, Color::Reset);
                } else {
                    assert_eq!(c.bg, Color::Reset);
                }
            }
        }
        assert_eq!(b[(1, 1)].bg, bg);
        assert_eq!(b[(4, 3)].fg, accent("auth"));
        t.draw(|f| draw(f, 9, 5, "api", bg)).unwrap();
    }
}
