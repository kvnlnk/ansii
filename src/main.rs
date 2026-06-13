use clap::Parser;
use image::GenericImageView;
use std::path::PathBuf;
use std::fs;

// ============================================================
// CLI
// ============================================================

#[derive(Parser)]
#[command(name = "ansii", version, about = "Convert images to ANSI/ASCII art")]
struct Cli {
    /// Path to the input image
    image: PathBuf,

    /// Output width in characters (height auto-scales)
    #[arg(short = 'w', long, default_value = "80")]
    width: u32,

    /// Character set for ASCII mode: 'blocks' (default), 'dots', 'classic', 'custom:<chars>'
    #[arg(short = 'c', long, default_value = "blocks")]
    charset: String,

    /// Output format: 'ansi' (truecolor escape codes, default), 'text' (plain text), 'svg'
    #[arg(short = 'f', long, default_value = "ansi")]
    format: String,

    /// Use 256-color palette instead of truecolor (smaller output)
    #[arg(long)]
    color256: bool,

    /// Enable Floyd-Steinberg dithering
    #[arg(short = 'd', long)]
    dither: bool,

    /// Output to file instead of stdout
    #[arg(short = 'o', long)]
    output: Option<PathBuf>,

    /// Invert colors (negative image)
    #[arg(long)]
    invert: bool,

    /// Gamma correction value (default 1.0)
    #[arg(long, default_value = "1.0")]
    gamma: f64,
}

// ============================================================
// Character sets
// ============================================================

fn get_charset(name: &str) -> Vec<char> {
    match name {
        "blocks" => vec![' ', '░', '▒', '▓', '█'],
        "dots" => vec![' ', '·', '•', '●', '⬤'],
        "classic" => vec![' ', '.', ':', '-', '=', '+', '*', '#', '%', '@'],
        _ if name.starts_with("custom:") => {
            name[7..].chars().collect()
        }
        _ => vec![' ', '░', '▒', '▓', '█'],
    }
}

// ============================================================
// Color helpers
// ============================================================

fn linear_to_srgb(c: f64) -> f64 {
    if c <= 0.0031308 {
        12.92 * c
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    }
}

fn srgb_to_linear(c: f64) -> f64 {
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

fn apply_gamma(r: u8, g: u8, b: u8, gamma: f64) -> (u8, u8, u8) {
    if (gamma - 1.0).abs() < 0.01 {
        return (r, g, b);
    }
    let rl = srgb_to_linear(r as f64 / 255.0);
    let gl = srgb_to_linear(g as f64 / 255.0);
    let bl = srgb_to_linear(b as f64 / 255.0);
    let adjusted = (rl.powf(gamma), gl.powf(gamma), bl.powf(gamma));
    (
        (linear_to_srgb(adjusted.0) * 255.0).round().clamp(0.0, 255.0) as u8,
        (linear_to_srgb(adjusted.1) * 255.0).round().clamp(0.0, 255.0) as u8,
        (linear_to_srgb(adjusted.2) * 255.0).round().clamp(0.0, 255.0) as u8,
    )
}

/// Map RGB to closest xterm 256-color index
fn rgb_to_256(r: u8, g: u8, b: u8) -> u8 {
    // 6x6x6 color cube (216 colors starting at index 16)
    let ri = (r as f64 / 255.0 * 5.0).round() as u8;
    let gi = (g as f64 / 255.0 * 5.0).round() as u8;
    let bi = (b as f64 / 255.0 * 5.0).round() as u8;
    16 + ri * 36 + gi * 6 + bi
}

fn luminance(r: u8, g: u8, b: u8) -> f64 {
    0.299 * r as f64 + 0.587 * g as f64 + 0.114 * b as f64
}

fn luma_to_char(luma: f64, chars: &[char]) -> char {
    let idx = ((luma / 255.0) * (chars.len() - 1) as f64).round() as usize;
    chars[idx.min(chars.len() - 1)]
}

// ============================================================
// Dithering (Floyd-Steinberg)
// ============================================================

#[derive(Clone, Copy)]
struct Pixel {
    r: f64,
    g: f64,
    b: f64,
}

fn floyd_steinberg(pixels: &mut Vec<Vec<Pixel>>, palette_fn: &dyn Fn(f64, f64, f64) -> (u8, u8, u8)) {
    let h = pixels.len();
    if h == 0 { return; }
    let w = pixels[0].len();

    for y in 0..h {
        for x in 0..w {
            let p = pixels[y][x];
            let old_r = p.r;
            let old_g = p.g;
            let old_b = p.b;

            let (qr, qg, qb) = palette_fn(
                (old_r * 255.0).round().clamp(0.0, 255.0),
                (old_g * 255.0).round().clamp(0.0, 255.0),
                (old_b * 255.0).round().clamp(0.0, 255.0),
            );

            let err_r = old_r - qr as f64;
            let err_g = old_g - qg as f64;
            let err_b = old_b - qb as f64;

            // Distribute error to neighbors
            if x + 1 < w {
                pixels[y][x + 1].r += err_r * 7.0 / 16.0;
                pixels[y][x + 1].g += err_g * 7.0 / 16.0;
                pixels[y][x + 1].b += err_b * 7.0 / 16.0;
            }
            if y + 1 < h {
                if x > 0 {
                    pixels[y + 1][x - 1].r += err_r * 3.0 / 16.0;
                    pixels[y + 1][x - 1].g += err_g * 3.0 / 16.0;
                    pixels[y + 1][x - 1].b += err_b * 3.0 / 16.0;
                }
                pixels[y + 1][x].r += err_r * 5.0 / 16.0;
                pixels[y + 1][x].g += err_g * 5.0 / 16.0;
                pixels[y + 1][x].b += err_b * 5.0 / 16.0;
                if x + 1 < w {
                    pixels[y + 1][x + 1].r += err_r * 1.0 / 16.0;
                    pixels[y + 1][x + 1].g += err_g * 1.0 / 16.0;
                    pixels[y + 1][x + 1].b += err_b * 1.0 / 16.0;
                }
            }
        }
    }
}

// ============================================================
// SVG output
// ============================================================

fn generate_svg(
    pixels: &[(u8, u8, u8, char)],
    width: u32,
    height: u32,
    cell_w: f64,
    cell_h: f64,
) -> String {
    let mut svg = String::new();
    svg.push_str(&format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="0 0 {w} {h}">
<style>text {{ font-family: 'Courier New', 'JetBrains Mono', monospace; font-size: {fs}px; }}</style>
<rect width="100%" height="100%" fill="#0d0d0d"/>
"##,
        w = width as f64 * cell_w,
        h = height as f64 * cell_h,
        fs = cell_h * 0.85,
    ));

    let mut current = String::new();
    for y in 0..height {
        current.clear();
        for x in 0..width {
            let idx = (y * width + x) as usize;
            if idx >= pixels.len() { continue; }
            let (r, g, b, ch) = pixels[idx];
            current.push_str(&format!(
                r#"<tspan fill="rgb({},{},{})">{}</tspan>"#,
                r, g, b, ch
            ));
        }
        svg.push_str(&format!(
            r#"<text x="{x}" y="{y}" xml:space="preserve">{content}</text>"#,
            x = 0,
            y = (y as f64 + 1.0) * cell_h * 0.85,
            content = current,
        ));
    }
    svg.push_str("</svg>\n");
    svg
}

// ============================================================
// Main
// ============================================================

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let cli = Cli::parse();

    // Load image
    let img = image::open(&cli.image)?;
    let (orig_w, orig_h) = img.dimensions();

    // Calculate output dimensions (terminal cells are ~2x taller than wide)
    let aspect_ratio = orig_h as f64 / orig_w as f64 * 0.5; // character cell aspect
    let out_w = cli.width.max(8);
    let out_h = (out_w as f64 * aspect_ratio).round().max(1.0) as u32;

    let img = img.resize_exact(out_w, out_h, image::imageops::FilterType::Lanczos3);

    let chars = get_charset(&cli.charset);

    // Extract pixels with gamma
    let mut pixel_grid: Vec<Vec<Pixel>> = Vec::with_capacity(out_h as usize);
    for y in 0..out_h {
        let mut row = Vec::with_capacity(out_w as usize);
        for x in 0..out_w {
            let px = img.get_pixel(x, y);
            let (r, g, b) = apply_gamma(px[0], px[1], px[2], cli.gamma);
            row.push(Pixel { r: r as f64, g: g as f64, b: b as f64 });
        }
        pixel_grid.push(row);
    }

    // Dither (only effective with 256-color mode)
    if cli.dither && cli.color256 {
        floyd_steinberg(&mut pixel_grid, &|r: f64, g: f64, b: f64| {
            let ri = (r / 255.0 * 5.0).round() as u8;
            let gi = (g / 255.0 * 5.0).round() as u8;
            let bi = (b / 255.0 * 5.0).round() as u8;
            (
                (ri as f64 / 5.0 * 255.0).round() as u8,
                (gi as f64 / 5.0 * 255.0).round() as u8,
                (bi as f64 / 5.0 * 255.0).round() as u8,
            )
        });
    }

    // Build output rows
    let mut output_rows: Vec<Vec<(u8, u8, u8, char)>> = Vec::new();
    for y in 0..out_h {
        let mut row = Vec::with_capacity(out_w as usize);
        for x in 0..out_w {
            let p = pixel_grid[y as usize][x as usize];
            let mut r = p.r.round().clamp(0.0, 255.0) as u8;
            let mut g = p.g.round().clamp(0.0, 255.0) as u8;
            let mut b = p.b.round().clamp(0.0, 255.0) as u8;
            if cli.invert {
                r = 255 - r;
                g = 255 - g;
                b = 255 - b;
            }
            let luma = luminance(r, g, b);
            let ch = luma_to_char(luma, &chars);
            row.push((r, g, b, ch));
        }
        output_rows.push(row);
    }

    // Flatten for SVG
    let flat: Vec<(u8, u8, u8, char)> = output_rows.iter().flatten().copied().collect();

    let output = match cli.format.as_str() {
        "text" => {
            let mut s = String::new();
            for row in &output_rows {
                for (_, _, _, ch) in row {
                    s.push(*ch);
                }
                s.push('\n');
            }
            s
        }
        "svg" => generate_svg(&flat, out_w, out_h, 10.0, 18.0),
        _ => {
            // ANSI truecolor output
            let mut s = String::new();
            for row in &output_rows {
                for (r, g, b, ch) in row {
                    if cli.color256 {
                        let idx = rgb_to_256(*r, *g, *b);
                        s.push_str(&format!("\x1b[38;5;{}m{}\x1b[0m", idx, ch));
                    } else {
                        s.push_str(&format!("\x1b[38;2;{};{};{}m{}\x1b[0m", r, g, b, ch));
                    }
                }
                s.push('\n');
            }
            s
        }
    };

    // Output
    if let Some(path) = &cli.output {
        fs::write(path, &output)?;
        eprintln!("Wrote {} bytes to {}", output.len(), path.display());
    } else {
        print!("{}", output);
    }

    Ok(())
}
