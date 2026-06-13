# ansii

Convert images to styled ANSI/ASCII art for your terminal, READMEs, and docs.

**Built with Rust.** Fast, zero-dependency runtime, single binary.

## Install

```bash
cargo install ansii
# OR clone and build
git clone https://github.com/kvnlnk/ansii.git
cd ansii
cargo build --release
./target/release/ansii image.png
```

## Usage

```bash
# Basic ANSI output with block characters (default)
ansii image.png

# ASCII text for READMEs
ansii image.png -f text -w 60

# SVG output with colored characters (perfect for docs)
ansii image.png -f svg -o output.svg

# With Floyd-Steinberg dithering (256-color mode)
ansii image.png --color256 --dither

# Different character sets
ansii image.png -c dots        # dot-based ascii
ansii image.png -c classic     # classic ascii (#, @, %, etc.)
ansii image.png -c 'custom: .oO#'  # custom characters

# Invert and adjust gamma
ansii image.png --invert --gamma 1.4
```

## Options

| Flag | Default | Description |
|------|---------|-------------|
| `-w, --width` | 80 | Output width in characters |
| `-c, --charset` | blocks | blocks, dots, classic, or custom:... |
| `-f, --format` | ansi | ansi (escape codes), text, or svg |
| `--color256` | off | Use 256-color palette instead of truecolor |
| `-d, --dither` | off | Enable Floyd-Steinberg dithering |
| `--invert` | off | Invert colors |
| `--gamma` | 1.0 | Gamma correction |
| `-o, --output` | stdout | Write to file |

## Formats

- **ansi** — ANSI truecolor escape codes. Pipe to a file, `cat` in terminal.
- **text** — Plain ASCII characters. Best for embedding in code comments.
- **svg** — Standalone SVG with colored text. Embed in READMEs directly.

## How it works

1. Loads the image with stb_image (via the `image` crate)
2. Applies gamma correction and optional dithering
3. Maps each pixel to a character based on luminance
4. Outputs ANSI escape codes, plain text, or SVG with color

## License

MIT
