//! 图片预览：解码图片并用半块字符（▀/▄）在终端里画出真彩画面
use ratatui::style::{Color, Style};
use ratatui::text::{Line, Span};

/// 把一张图渲染成若干行（每行 width 个字符宽）
/// 终端字符高宽比约 1:2，所以一个字符用上下两个像素（半块）
pub fn render(path: &str, width: usize, height: usize) -> Option<Vec<Line<'static>>> {
    if width == 0 || height == 0 {
        return None;
    }
    let img = image::open(path).ok()?;
    // 每行字符覆盖 2 个垂直像素
    let cols = width;
    let rows = height;
    let px_w = cols as u32;
    let px_h = (rows * 2) as u32;
    let rgb = img.to_rgb8();
    let scaled = image::imageops::resize(
        &rgb,
        px_w,
        px_h,
        image::imageops::FilterType::Triangle,
    );

    let mut out: Vec<Line<'static>> = Vec::with_capacity(rows);
    for r in 0..rows {
        let mut spans: Vec<Span> = Vec::with_capacity(cols);
        for c in 0..cols {
            let top = scaled.get_pixel(c as u32, (r * 2) as u32);
            let bot_y = ((r * 2 + 1) as u32).min(px_h.saturating_sub(1));
            let bot = scaled.get_pixel(c as u32, bot_y);
            let fg = Color::Rgb(top[0], top[1], top[2]);
            let bg = Color::Rgb(bot[0], bot[1], bot[2]);
            spans.push(Span::styled("▀", Style::default().fg(fg).bg(bg)));
        }
        out.push(Line::from(spans));
    }
    Some(out)
}

/// 是否是可预览的图片
pub fn is_image(path: &str) -> bool {
    let p = path.to_lowercase();
    [".png", ".jpg", ".jpeg", ".gif", ".webp", ".bmp"]
        .iter()
        .any(|e| p.ends_with(e))
}
