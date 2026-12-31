// cordillera in C: a mountain range for each word, the same one that src/lib.rs draws.
//
//   cc -O2 -std=c11 -ffp-contract=off -o cordillera c/cordillera.c -lm
//
// Without -ffp-contract=off, some computers join a product and a sum in one step, and the last
// digit can change.
#define _POSIX_C_SOURCE 200809L
#include <math.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>
#include <unistd.h>

#define VERSION "0.2.0"

static const char HELP[] =
    "cordillera: a mountain range in your terminal, a different one for each word\n"
    "\n"
    "Usage: cordillera [words] [options]\n"
    "\n"
    "  The same words always draw the same mountains. Without any, it makes some up.\n"
    "\n"
    "Options:\n"
    "  -t, --time <dawn|day|dusk|night>  the light (dusk)\n"
    "  -w, --width <columns>             from 20 to 400 (80)\n"
    "  -l, --lines <lines>               from 8 to 200 (24)\n"
    "      --color                       colours even when it is not a terminal\n"
    "      --plain                       only text, without colours\n"
    "      --svg                         a picture, to save in a file\n"
    "  -h, --help                        this\n"
    "  -V, --version                     the version\n";

typedef struct {
    uint8_t r, g, b;
} Rgb;

static bool same(Rgb a, Rgb b) { return a.r == b.r && a.g == b.g && a.b == b.b; }

static double unit(double t) { return t < 0.0 ? 0.0 : t > 1.0 ? 1.0 : t; }

static uint8_t blend(uint8_t a, uint8_t b, double t) { return (uint8_t)floor(a + (b - a) * t + 0.5); }

// From one colour (0.0) to another one (1.0).
static Rgb mix(Rgb a, Rgb b, double t) {
    t = unit(t);
    return (Rgb){blend(a.r, b.r, t), blend(a.g, b.g, t), blend(a.b, b.b, t)};
}

typedef enum { DAWN, DAY, DUSK, NIGHT, HOURS } Hour;

static const char *const NAMES[HOURS] = {"dawn", "day", "dusk", "night"};

typedef struct {
    Rgb sky[3], sun, rock, snow, haze;
} Palette;

static const Palette PALETTES[HOURS] = {
    [DAWN] = {{{0x35, 0x42, 0x6e}, {0x9a, 0x7f, 0xa8}, {0xf6, 0xc9, 0xa8}}, {0xff, 0xf0, 0xc9}, {0x5d, 0x5a, 0x78}, {0xff, 0xe3, 0xdc}, {0xe3, 0xb3, 0xab}},
    [DAY] = {{{0x2f, 0x7f, 0xd0}, {0x7d, 0xb8, 0xea}, {0xd9, 0xee, 0xfb}}, {0xff, 0xfb, 0xe6}, {0x6f, 0x6a, 0x68}, {0xff, 0xff, 0xff}, {0xb9, 0xd3, 0xe6}},
    [DUSK] = {{{0x2a, 0x1f, 0x4e}, {0xb0, 0x47, 0x6b}, {0xff, 0xa5, 0x52}}, {0xff, 0xe0, 0x8a}, {0x4d, 0x35, 0x54}, {0xff, 0xb5, 0x9e}, {0xd9, 0x70, 0x5f}},
    [NIGHT] = {{{0x05, 0x07, 0x0f}, {0x0d, 0x15, 0x30}, {0x1f, 0x2d, 0x52}}, {0xf1, 0xf3, 0xe4}, {0x14, 0x1a, 0x30}, {0x8f, 0xa3, 0xcf}, {0x26, 0x34, 0x5c}},
};

// FNV-1a of the words, with a space between them. Capitals are the same as small letters, from A to Z and from À to Þ.
static uint64_t seed_of(char *const *words, int count) {
    uint64_t hash = 0xcbf29ce484222325u;
    for (int i = 0; i < count; i++) {
        if (i) hash = (hash ^ ' ') * 0x100000001b3u;
        uint8_t before = 0;
        for (const char *c = words[i]; *c; c++) {
            uint8_t b = (uint8_t)*c;
            bool capital = (b >= 'A' && b <= 'Z') || (before == 0xc3 && b >= 0x80 && b <= 0x9e && b != 0x97);
            hash = (hash ^ (uint8_t)(capital ? b + 32 : b)) * 0x100000001b3u;
            before = b;
        }
    }
    return hash;
}

// SplitMix64 over a seed and a position, as a number from 0.0 to 1.0.
static double chance(uint64_t seed, int64_t at) {
    uint64_t z = seed + (uint64_t)at * 0x9e3779b97f4a7c15u;
    z = (z ^ (z >> 30)) * 0xbf58476d1ce4e5b9u;
    z = (z ^ (z >> 27)) * 0x94d049bb133111ebu;
    return (double)((z ^ (z >> 31)) >> 11) / 9007199254740992.0;
}

// e to the minus x, only with sums and products.
static double fade(double x) {
    double s = x / -1024.0;
    double e = 1.0 + s * (1.0 + s / 2.0 * (1.0 + s / 3.0 * (1.0 + s / 4.0)));
    for (int i = 0; i < 10; i++) e *= e;
    return e;
}

static double noise(uint64_t seed, double x) {
    double i = floor(x), f = x - i;
    double a = chance(seed, (int64_t)i), b = chance(seed, (int64_t)i + 1);
    return a + (b - a) * f * f * (3.0 - 2.0 * f);
}

// The profile of a range: sharp ridges, with smaller ones on top of them.
static double ridge(uint64_t seed, double x) {
    double sum = 0.0, size = 1.0, total = 0.0, step = 1.0;
    for (uint64_t octave = 0; octave < 6; octave++) {
        double n = noise(seed + octave * 7919, x * step);
        sum += (1.0 - fabs(2.0 * n - 1.0)) * size;
        total += size;
        size *= 0.5;
        step *= 2.1;
    }
    return sum / total;
}

typedef struct {
    double base, rise, peaks, haze, snow;
} Range;

static const Range RANGES[] = {
    {0.40, 0.30, 6.0, 0.72, 0.60},
    {0.30, 0.56, 4.0, 0.30, 0.56},
    {0.18, 0.26, 5.0, 0.22, 2.0},
    {0.05, 0.17, 3.0, 0.0, 2.0},
};

static double top(const Range *range, uint64_t own, double across) {
    double r = ridge(own, across * range->peaks + 10.0);
    return range->base + range->rise * (r * sqrt(sqrt(r)));
}

static Rgb *scene(uint64_t seed, int width, int height, Hour hour) {
    const Palette *p = &PALETTES[hour];
    double w = width, h = height;
    Rgb *pixels = malloc(sizeof(Rgb) * (size_t)width * (size_t)height);
    if (!pixels) exit(1);

    // The sky, with its sun (or its moon, and the stars).
    bool night = hour == NIGHT;
    double sun_x = w * (0.18 + 0.64 * chance(seed, -1));
    double sun_y = h * (hour == DAY || night ? 0.16 : 0.36);
    double size = h * (hour == DUSK ? 0.085 : 0.06);
    for (int y = 0; y < height; y++) {
        double f = y / (h * 0.72);
        Rgb sky = f < 0.5 ? mix(p->sky[0], p->sky[1], f * 2.0) : mix(p->sky[1], p->sky[2], f * 2.0 - 1.0);
        for (int x = 0; x < width; x++) {
            int at = y * width + x;
            double dx = x + 0.5 - sun_x, dy = y + 0.5 - sun_y;
            double far = sqrt(dx * dx + dy * dy);
            if (far < size) pixels[at] = p->sun;
            else if (night && chance(seed ^ 0x57a5, at) > 0.985) pixels[at] = mix(sky, p->snow, 0.35 + 0.65 * chance(seed, at));
            else pixels[at] = mix(sky, p->sun, 0.42 * fade((far - size) / (h * 0.16)));
        }
    }

    // The ranges, the nearest one last.
    for (int i = 0; i < 4; i++) {
        const Range *range = &RANGES[i];
        uint64_t own = seed + 1 + (uint64_t)i * 104729;
        Rgb rock = mix(mix(p->rock, (Rgb){0, 0, 0}, 0.2 * i), p->haze, range->haze);
        for (int x = 0; x < width; x++) {
            double peak = top(range, own, x / w);
            for (int y = 0; y < height; y++) {
                double up = 1.0 - (y + 0.5) / h;
                if (up > peak) continue;
                // Each spur runs down from the ridge: the slope up there tells which side of it this is.
                double down = (peak - up) * h;
                double wander = 2.5 * noise(own ^ 0xfa11, y / 3.0);
                double lean = x + down * 0.45 * (sun_x > x ? -1.0 : 1.0) + wander;
                double slope = (top(range, own, (lean + 1.5) / w) - top(range, own, (lean - 1.5) / w)) * h * (sun_x > lean ? -1.0 : 1.0);
                double lit = unit(0.5 + slope * 0.28);
                double snowline = range->snow + 0.10 * (noise(own ^ 0x5000, lean / 2.5) - 0.5) + 0.05 * (1.0 - lit);
                Rgb ground = up > snowline ? mix(p->snow, p->haze, range->haze * 0.6) : rock;
                Rgb color = mix(mix(ground, (Rgb){8, 8, 24}, 0.38 * (1.0 - lit)), p->sun, 0.12 * lit);
                double mist = 0.35 * unit(1.0 - (up - range->base) / range->rise) * sqrt(range->haze);
                pixels[y * width + x] = mix(color, p->haze, mist);
            }
        }
    }

    // The city in the valley: its lights, when there is little sun.
    if (hour != DAY) {
        int deep = height / 9 > 1 ? height / 9 : 1;
        for (int at = (height - deep) * width; at < height * width; at++) {
            if (chance(seed ^ 0xc17f, at) > 0.86) {
                Rgb warm = mix((Rgb){255, 214, 130}, (Rgb){255, 250, 230}, chance(seed ^ 0xb1b, at));
                pixels[at] = mix(pixels[at], warm, night ? 0.95 : 0.6);
            }
        }
    }
    return pixels;
}

// For a terminal with colours: each character is two pixels, one over the other.
static void ansi(const Rgb *pixels, int width, int height) {
    for (int y = 0; y < height; y += 2) {
        const Rgb *a = pixels + y * width, *b = a + width;
        for (int x = 0; x < width; x++) {
            if (!x || !same(a[x], a[x - 1]) || !same(b[x], b[x - 1]))
                printf("\x1b[38;2;%d;%d;%d;48;2;%d;%d;%dm", a[x].r, a[x].g, a[x].b, b[x].r, b[x].g, b[x].b);
            fputs("▀", stdout);
        }
        fputs("\x1b[0m\n", stdout);
    }
}

// Without colours: the lighter, the denser.
static void plain(const Rgb *pixels, int width, int height) {
    for (int y = 0; y < height; y += 2) {
        char row[401];
        int end = 0;
        for (int x = 0; x < width; x++) {
            Rgb c = pixels[y * width + x];
            int ink = (int)((0.299 * c.r + 0.587 * c.g + 0.114 * c.b) / 255.0 * 10.0);
            row[x] = " .:-=+*#%@"[ink < 9 ? ink : 9];
            if (row[x] != ' ') end = x + 1;
        }
        printf("%.*s\n", end, row);
    }
}

// As a picture. Pixels of the same colour in a row go together.
static void svg(const Rgb *pixels, int width, int height) {
    printf("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"%d\" height=\"%d\" viewBox=\"0 0 %d %d\" shape-rendering=\"crispEdges\">\n",
           width * 8, height * 8, width, height);
    for (int y = 0; y < height; y++) {
        const Rgb *row = pixels + y * width;
        for (int x = 0, run; x < width; x += run) {
            for (run = 1; x + run < width && same(row[x], row[x + run]);) run++;
            printf("<path fill=\"#%02x%02x%02x\" d=\"M%d %dh%dv1h-%dz\"/>\n", row[x].r, row[x].g, row[x].b, x, y, run, run);
        }
    }
    puts("</svg>");
}

static int wrong(const char *why, const char *what) {
    fprintf(stderr, "cordillera: %s%s. Try --help\n", why, what);
    return 2;
}

static bool number(const char *text, int low, int high, int *out) {
    if (!text) return false;
    if (*text == '+') text++;
    if (!*text || strspn(text, "0123456789") != strlen(text)) return false;
    unsigned long long n = strtoull(text, NULL, 10);
    if (n < (unsigned)low || n > (unsigned)high) return false;
    *out = (int)n;
    return true;
}

int main(int argc, char **argv) {
    enum { AUTO, COLOR, PLAIN, SVG } output = AUTO;
    Hour hour = DUSK;
    int width = 80, lines = 24, count = 0;
    char **words = argv; // The words take the place of the arguments already read.
    for (int i = 1; i < argc; i++) {
        const char *arg = argv[i];
        if (!strcmp(arg, "-h") || !strcmp(arg, "--help")) return fputs(HELP, stdout), 0;
        if (!strcmp(arg, "-V") || !strcmp(arg, "--version")) return puts("cordillera " VERSION), 0;
        if (!strcmp(arg, "-t") || !strcmp(arg, "--time")) {
            const char *name = ++i < argc ? argv[i] : "";
            for (hour = DAWN; hour < HOURS && strcmp(name, NAMES[hour]);) hour++;
            if (hour == HOURS) return wrong("--time takes dawn, day, dusk or night", "");
        } else if (!strcmp(arg, "-w") || !strcmp(arg, "--width")) {
            if (!number(++i < argc ? argv[i] : NULL, 20, 400, &width)) return wrong("--width takes a number from 20 to 400", "");
        } else if (!strcmp(arg, "-l") || !strcmp(arg, "--lines")) {
            if (!number(++i < argc ? argv[i] : NULL, 8, 200, &lines)) return wrong("--lines takes a number from 8 to 200", "");
        } else if (!strcmp(arg, "--color")) output = COLOR;
        else if (!strcmp(arg, "--plain")) output = PLAIN;
        else if (!strcmp(arg, "--svg")) output = SVG;
        else if (arg[0] == '-' && arg[1]) return wrong("I do not know ", arg);
        else words[count++] = argv[i];
    }

    struct timespec now;
    clock_gettime(CLOCK_REALTIME, &now);
    uint64_t seed = count ? seed_of(words, count) : (uint64_t)now.tv_sec * 1000000000u + (uint64_t)now.tv_nsec;
    Rgb *pixels = scene(seed, width, lines * 2, hour);
    if (output == AUTO) output = !getenv("NO_COLOR") && isatty(STDOUT_FILENO) ? COLOR : PLAIN;
    (output == SVG ? svg : output == COLOR ? ansi : plain)(pixels, width, lines * 2);
    free(pixels);
    return 0;
}
