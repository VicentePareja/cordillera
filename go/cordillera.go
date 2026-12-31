// cordillera in Go: a mountain range for each word, the same one that src/lib.rs draws.
//
//	go run go/cordillera.go santiago
//
// On some computers Go joins a product and a sum in one step, and the last digit can change.
// A product inside float64( ) is rounded on its own, so that is how they are written here.
package main

import (
	"bytes"
	"fmt"
	"math"
	"os"
	"strconv"
	"strings"
	"time"
)

const version = "0.2.0"

const help = `cordillera: a mountain range in your terminal, a different one for each word

Usage: cordillera [words] [options]

  The same words always draw the same mountains. Without any, it makes some up.

Options:
  -t, --time <dawn|day|dusk|night>  the light (dusk)
  -w, --width <columns>             from 20 to 400 (80)
  -l, --lines <lines>               from 8 to 200 (24)
      --color                       colours even when it is not a terminal
      --plain                       only text, without colours
      --svg                         a picture, to save in a file
  -h, --help                        this
  -V, --version                     the version
`

type rgb struct{ r, g, b uint8 }

func hex(c uint32) rgb { return rgb{uint8(c >> 16), uint8(c >> 8), uint8(c)} }

func unit(t float64) float64 { return min(max(t, 0), 1) }

// mix goes from this colour (0.0) to another one (1.0).
func (a rgb) mix(b rgb, t float64) rgb {
	t = unit(t)
	blend := func(p, q uint8) uint8 {
		return uint8(math.Floor(float64(p) + float64((float64(q)-float64(p))*t) + 0.5))
	}
	return rgb{blend(a.r, b.r), blend(a.g, b.g), blend(a.b, b.b)}
}

type palette struct {
	sky                   [3]rgb
	sun, rock, snow, haze rgb
}

var palettes = map[string]palette{
	"dawn":  {[3]rgb{hex(0x35426e), hex(0x9a7fa8), hex(0xf6c9a8)}, hex(0xfff0c9), hex(0x5d5a78), hex(0xffe3dc), hex(0xe3b3ab)},
	"day":   {[3]rgb{hex(0x2f7fd0), hex(0x7db8ea), hex(0xd9eefb)}, hex(0xfffbe6), hex(0x6f6a68), hex(0xffffff), hex(0xb9d3e6)},
	"dusk":  {[3]rgb{hex(0x2a1f4e), hex(0xb0476b), hex(0xffa552)}, hex(0xffe08a), hex(0x4d3554), hex(0xffb59e), hex(0xd9705f)},
	"night": {[3]rgb{hex(0x05070f), hex(0x0d1530), hex(0x1f2d52)}, hex(0xf1f3e4), hex(0x141a30), hex(0x8fa3cf), hex(0x26345c)},
}

// seedOf is FNV-1a. Capitals are the same as small letters, from A to Z and from À to Þ.
func seedOf(word string) uint64 {
	hash, before := uint64(0xcbf29ce484222325), byte(0)
	for _, b := range []byte(word) {
		small := b
		if b >= 'A' && b <= 'Z' || before == 0xc3 && b >= 0x80 && b <= 0x9e && b != 0x97 {
			small += 32
		}
		hash = (hash ^ uint64(small)) * 0x100000001b3
		before = b
	}
	return hash
}

// chance is SplitMix64 over a seed and a position, as a number from 0.0 to 1.0.
func chance(seed uint64, at int) float64 {
	z := seed + uint64(at)*0x9e3779b97f4a7c15
	z = (z ^ z>>30) * 0xbf58476d1ce4e5b9
	z = (z ^ z>>27) * 0x94d049bb133111eb
	return float64((z^z>>31)>>11) / (1 << 53)
}

// fade is e to the minus x, only with sums and products.
func fade(x float64) float64 {
	s := x / -1024
	e := 1 + s/4
	e = 1 + float64(s/3*e)
	e = 1 + float64(s/2*e)
	e = 1 + float64(s*e)
	for range 10 {
		e *= e
	}
	return e
}

func noise(seed uint64, x float64) float64 {
	i := math.Floor(x)
	f := x - i
	a, b := chance(seed, int(i)), chance(seed, int(i)+1)
	return a + float64((b-a)*f*f*(3-float64(2*f)))
}

// ridge is the profile of a range: sharp ridges, with smaller ones on top of them.
func ridge(seed uint64, x float64) float64 {
	sum, size, total, step := 0.0, 1.0, 0.0, 1.0
	for octave := range uint64(6) {
		n := noise(seed+octave*7919, float64(x*step))
		sum += float64((1 - math.Abs(float64(2*n)-1)) * size)
		total += size
		size *= 0.5
		step *= 2.1
	}
	return sum / total
}

// ranges, from the farthest to the nearest: how high its foot is, how much it climbs from there,
// how many ridges fit across, how much air there is in front of it and where its snow starts.
var ranges = []struct{ base, rise, peaks, haze, snow float64 }{
	{0.40, 0.30, 6, 0.72, 0.60},
	{0.30, 0.56, 4, 0.30, 0.56},
	{0.18, 0.26, 5, 0.22, 2},
	{0.05, 0.17, 3, 0, 2},
}

func side(before bool) float64 {
	if before {
		return -1
	}
	return 1
}

type scene struct {
	width, height int
	pixels        []rgb
}

func draw(seed uint64, width, height int, hour string) scene {
	p := palettes[hour]
	w, h := float64(width), float64(height)
	pixels := make([]rgb, 0, width*height)

	// The sky, with its sun (or its moon, and the stars).
	night := hour == "night"
	high, big := 0.36, 0.06
	if hour == "day" || night {
		high = 0.16
	}
	if hour == "dusk" {
		big = 0.085
	}
	sunX := float64(w * (0.18 + float64(0.64*chance(seed, -1))))
	sunY, size := float64(h*high), float64(h*big)
	for y := range height {
		var sky rgb
		if f := float64(y) / (h * 0.72); f < 0.5 {
			sky = p.sky[0].mix(p.sky[1], f*2)
		} else {
			sky = p.sky[1].mix(p.sky[2], float64(f*2)-1)
		}
		for x := range width {
			at := y*width + x
			dx, dy := float64(x)+0.5-sunX, float64(y)+0.5-sunY
			far := math.Sqrt(float64(dx*dx) + float64(dy*dy))
			switch {
			case far < size:
				pixels = append(pixels, p.sun)
			case night && chance(seed^0x57a5, at) > 0.985:
				pixels = append(pixels, sky.mix(p.snow, 0.35+float64(0.65*chance(seed, at))))
			default:
				pixels = append(pixels, sky.mix(p.sun, 0.42*fade((far-size)/(h*0.16))))
			}
		}
	}

	// The ranges, the nearest one last.
	for i, r := range ranges {
		own := seed + 1 + uint64(i)*104729
		top := func(x float64) float64 {
			n := ridge(own, float64(x/w*r.peaks)+10)
			return r.base + float64(r.rise*(n*math.Sqrt(math.Sqrt(n))))
		}
		rock := p.rock.mix(rgb{}, 0.2*float64(i)).mix(p.haze, r.haze)
		for x := range width {
			peak := top(float64(x))
			for y := range height {
				up := 1 - (float64(y)+0.5)/h
				if up > peak {
					continue
				}
				// Each spur runs down from the ridge: the slope up there tells which side of it this is.
				down := float64((peak - up) * h)
				wander := float64(2.5 * noise(own^0xfa11, float64(y)/3))
				lean := float64(x) + float64(down*0.45*side(sunX > float64(x))) + wander
				slope := float64((top(lean+1.5) - top(lean-1.5)) * h * side(sunX > lean))
				lit := unit(0.5 + float64(slope*0.28))
				snowline := r.snow + float64(0.10*(noise(own^0x5000, lean/2.5)-0.5)) + float64(0.05*(1-lit))
				ground := rock
				if up > snowline {
					ground = p.snow.mix(p.haze, r.haze*0.6)
				}
				color := ground.mix(rgb{8, 8, 24}, 0.38*(1-lit)).mix(p.sun, 0.12*lit)
				mist := 0.35 * unit(1-(up-r.base)/r.rise) * math.Sqrt(r.haze)
				pixels[y*width+x] = color.mix(p.haze, mist)
			}
		}
	}

	// The city in the valley: its lights, when there is little sun.
	if hour != "day" {
		on := 0.6
		if night {
			on = 0.95
		}
		for at := (height - max(height/9, 1)) * width; at < height*width; at++ {
			if chance(seed^0xc17f, at) > 0.86 {
				warm := rgb{255, 214, 130}.mix(rgb{255, 250, 230}, chance(seed^0xb1b, at))
				pixels[at] = pixels[at].mix(warm, on)
			}
		}
	}
	return scene{width, height, pixels}
}

func (s scene) row(y int) []rgb { return s.pixels[y*s.width : (y+1)*s.width] }

// ansi is for a terminal with colours: each character is two pixels, one over the other.
func (s scene) ansi(out *bytes.Buffer) {
	for y := 0; y < s.height; y += 2 {
		above, below := s.row(y), s.row(y+1)
		for x, a := range above {
			b := below[x]
			if x == 0 || a != above[x-1] || b != below[x-1] {
				fmt.Fprintf(out, "\x1b[38;2;%d;%d;%d;48;2;%d;%d;%dm", a.r, a.g, a.b, b.r, b.g, b.b)
			}
			out.WriteString("▀")
		}
		out.WriteString("\x1b[0m\n")
	}
}

// plain goes without colours: the lighter, the denser.
func (s scene) plain(out *bytes.Buffer) {
	for y := 0; y < s.height; y += 2 {
		row := make([]byte, s.width)
		for x, c := range s.row(y) {
			light := float64(0.299*float64(c.r)) + float64(0.587*float64(c.g)) + float64(0.114*float64(c.b))
			row[x] = " .:-=+*#%@"[min(int(light/255*10), 9)]
		}
		out.Write(bytes.TrimRight(row, " "))
		out.WriteByte('\n')
	}
}

// svg is a picture. Pixels of the same colour in a row go together.
func (s scene) svg(out *bytes.Buffer) {
	fmt.Fprintf(out, "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"%d\" height=\"%d\" viewBox=\"0 0 %d %d\" shape-rendering=\"crispEdges\">\n",
		s.width*8, s.height*8, s.width, s.height)
	for y := range s.height {
		row := s.row(y)
		for x := 0; x < s.width; {
			c, run := row[x], 1
			for x+run < s.width && row[x+run] == c {
				run++
			}
			fmt.Fprintf(out, "<path fill=\"#%02x%02x%02x\" d=\"M%d %dh%dv1h-%dz\"/>\n", c.r, c.g, c.b, x, y, run, run)
			x += run
		}
	}
	out.WriteString("</svg>\n")
}

func number(name, text string, low, high int) (int, error) {
	n, err := strconv.Atoi(text)
	if err != nil || n < low || n > high {
		return 0, fmt.Errorf("%s takes a number from %d to %d", name, low, high)
	}
	return n, nil
}

func isTerminal(f *os.File) bool {
	info, err := f.Stat()
	return err == nil && info.Mode()&os.ModeCharDevice != 0
}

func run(args []string, out *bytes.Buffer) (err error) {
	var words []string
	hour, width, lines, output := "dusk", 80, 24, ""
	next := func() string {
		if len(args) == 0 {
			return ""
		}
		arg := args[0]
		args = args[1:]
		return arg
	}
	for len(args) > 0 {
		switch arg := next(); arg {
		case "-h", "--help":
			out.WriteString(help)
			return nil
		case "-V", "--version":
			fmt.Fprintf(out, "cordillera %s\n", version)
			return nil
		case "-t", "--time":
			hour = next()
			if _, known := palettes[hour]; !known {
				return fmt.Errorf("--time takes dawn, day, dusk or night")
			}
		case "-w", "--width":
			if width, err = number("--width", next(), 20, 400); err != nil {
				return err
			}
		case "-l", "--lines":
			if lines, err = number("--lines", next(), 8, 200); err != nil {
				return err
			}
		case "--color", "--plain", "--svg":
			output = arg
		default:
			if strings.HasPrefix(arg, "-") && arg != "-" {
				return fmt.Errorf("I do not know %s", arg)
			}
			words = append(words, arg)
		}
	}

	seed := uint64(time.Now().UnixNano())
	if words != nil {
		seed = seedOf(strings.Join(words, " "))
	}
	s := draw(seed, width, lines*2, hour)
	_, gray := os.LookupEnv("NO_COLOR")
	switch {
	case output == "--svg":
		s.svg(out)
	case output == "--color" || output == "" && !gray && isTerminal(os.Stdout):
		s.ansi(out)
	default:
		s.plain(out)
	}
	return nil
}

func main() {
	var out bytes.Buffer
	if err := run(os.Args[1:], &out); err != nil {
		fmt.Fprintf(os.Stderr, "cordillera: %v. Try --help\n", err)
		os.Exit(2)
	}
	os.Stdout.Write(out.Bytes())
}
