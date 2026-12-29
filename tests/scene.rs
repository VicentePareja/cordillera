use cordillera::{seed, Hour, Scene};

const HOURS: [Hour; 4] = [Hour::Dawn, Hour::Day, Hour::Dusk, Hour::Night];

#[test]
fn the_same_word_draws_the_same_mountains() {
    for hour in HOURS {
        let draw = || Scene::new(seed("Aconcagua"), 80, 48, hour).ansi();
        assert_eq!(draw(), draw());
    }
    assert_eq!(seed("Aconcagua"), seed("aconcagua"));
}

#[test]
fn another_word_draws_others() {
    let draw = |word| Scene::new(seed(word), 80, 48, Hour::Dusk).ansi();
    assert_ne!(draw("aconcagua"), draw("tupungato"));
}

#[test]
fn it_fits_where_it_is_told() {
    for (w, lines) in [(20, 8), (80, 24), (400, 200)] {
        for hour in HOURS {
            let scene = Scene::new(7, w, lines * 2, hour);
            let ansi = scene.ansi();
            assert_eq!(ansi.lines().count(), lines);
            assert!(ansi.lines().all(|l| l.matches('▀').count() == w && l.ends_with("\x1b[0m")));
            assert_eq!(scene.plain().lines().count(), lines);
            assert!(scene.plain().lines().all(|l| l.len() <= w));
        }
    }
}

#[test]
fn plain_text_is_only_text() {
    assert!(Scene::new(3, 80, 48, Hour::Dawn).plain().bytes().all(|b| b == b'\n' || (32..127).contains(&b)));
}

#[test]
fn the_picture_covers_every_pixel_once() {
    let scene = Scene::new(11, 60, 40, Hour::Night);
    let covered: usize =
        scene.svg(4).lines().filter_map(|l| l.split_once("h")?.1.split_once("v1h-")?.0.rsplit('h').next()?.parse::<usize>().ok()).sum();
    assert_eq!(covered, 60 * 40);
}
