//! Графические протоколы: размещение, прокрутка, удаление и ответы.

use dimaster_grid::{Size, Terminal};
use proptest::prelude::*;

fn run(rows: usize, cols: usize, input: &str) -> Terminal {
    let mut term = Terminal::new(Size { rows, cols });
    term.advance(input.as_bytes());
    term
}

// (строка экрана, колонка, ширина, высота) каждой видимой картинки
fn images(term: &Terminal) -> Vec<(usize, usize, usize, usize)> {
    let rows = term.screen().rows().iter().enumerate();
    rows.flat_map(|(y, r)| r.images.iter().map(move |p| (y, p.col, p.cols, p.rows)))
        .collect()
}

fn history_images(term: &Terminal) -> usize {
    term.screen().history().map(|r| r.images.len()).sum()
}

// 20x40 пикселей RGBA = 2x2 ячейки по 10x20
fn rgba(keys: &str) -> String {
    let data = "/wAA".repeat(20 * 40 * 4 / 3 + 1);
    format!("\x1b_G{keys},f=32,s=20,v=40;{data}\x1b\\")
}

#[test]
fn kitty_places_image_and_moves_cursor() {
    let mut term = run(6, 20, &rgba("a=T,i=7"));
    assert_eq!(images(&term), [(0, 0, 2, 2)]);
    assert_eq!((term.cursor().row, term.cursor().col), (1, 2));
    assert_eq!(term.take_reply(), b"\x1b_Gi=7;OK\x1b\\");
}

#[test]
fn kitty_chunks_put_and_delete() {
    let full = rgba("a=t,i=3,q=2");
    let (header, data) = full[3..full.len() - 2].split_once(';').unwrap();
    let (first, second) = data.split_at(400);
    let mut term = run(6, 20, &format!("\x1b_G{header},m=1;{first}\x1b\\"));
    term.advance(format!("\x1b_Gm=0;{second}\x1b\\").as_bytes());
    assert!(images(&term).is_empty());
    term.advance(b"\x1b_Ga=p,i=3,c=4,C=1,q=2\x1b\\");
    assert_eq!(images(&term), [(0, 0, 4, 4)]);
    term.advance(b"\x1b_Ga=d,d=i,i=3\x1b\\");
    assert!(images(&term).is_empty());
}

#[test]
fn query_answers_without_showing() {
    let mut term = run(3, 10, "\x1b_Gi=31,s=1,v=1,a=q,t=d,f=24;AAAA\x1b\\\x1b[c");
    assert_eq!(term.take_reply(), b"\x1b_Gi=31;OK\x1b\\\x1b[?62;4;22c");
    assert!(images(&term).is_empty());
}

#[test]
fn images_scroll_into_history_unless_disabled() {
    let mut term = run(3, 20, &rgba("a=T"));
    term.advance(b"\r\n\n\n\n");
    assert!(images(&term).is_empty());
    assert_eq!(history_images(&term), 1);
    let mut off = run(3, 20, "");
    off.set_images_scroll(false);
    off.advance(format!("{}\r\n\n\n\n", rgba("a=T")).as_bytes());
    assert_eq!(history_images(&off), 0);
}

#[test]
fn clear_screen_and_reflow() {
    let mut term = run(6, 20, &format!("ab{}", rgba("a=T")));
    term.resize(Size { rows: 6, cols: 10 });
    assert_eq!(images(&term), [(0, 2, 2, 2)]);
    term.advance(b"\x1b[2J");
    assert!(images(&term).is_empty());
}

#[test]
fn sixel_iterm_and_own_protocol() {
    let sixel = run(6, 20, "\x1bPq#1;2;100;0;0#1!20~\x1b\\");
    assert_eq!(images(&sixel), [(0, 0, 2, 1)]);
    assert_eq!(sixel.cursor().row, 1);
    // PNG 1x1
    let png = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mP8z8BQDwAEhQGAhWpmIQAAAABJRU5ErkJggg==";
    let iterm = run(
        6,
        20,
        &format!("\x1b]1337;File=inline=1;width=3;height=2:{png}\x07"),
    );
    assert_eq!(images(&iterm), [(0, 0, 3, 2)]);
    let own = run(6, 20, &format!("\x1b_Da=show,c=4;{png}\x1b\\"));
    assert_eq!(images(&own), [(0, 0, 4, 2)]);
}

#[test]
fn kitty_unicode_placeholders_animation_and_tmux_dcs() {
    // Виртуальное размещение U=1 не ставит картинку в строку, а ждёт U+10EEEE
    let mut term = run(6, 20, &rgba("a=T,i=42,p=3,U=1,c=4,r=2"));
    assert!(images(&term).is_empty());
    let vp = term.virtual_placement(42, 3).unwrap();
    assert_eq!((vp.cols, vp.rows), (4, 2));
    // Клетка-плейсхолдер с цветом fg=#00002a (id=42), underline_color=#000003 (p=3), row=1, col=2
    term.advance("\x1b[38;2;0;0;42m\x1b[58;2;0;0;3m\u{10EEEE}\u{030D}\u{030E}".as_bytes());
    let row = &term.screen().rows()[0];
    let cell = &row.cells[0];
    let info = dimaster_grid::placeholder_info(cell, row.extra(0)).unwrap();
    assert_eq!(
        (info.image_id, info.placement_id, info.row, info.col),
        (42, 3, 1, 2)
    );

    // Анимация a=f и a=a
    term.advance(rgba("a=f,i=42,z=50").as_bytes());
    assert_eq!(vp.picture.animation.read().frames.len(), 2);
    term.advance(b"\x1b_Ga=a,i=42,s=1\x1b\\");
    assert_eq!(vp.picture.current_frame().1, None);
    term.advance(b"\x1b_Ga=a,i=42,s=3,v=1\x1b\\");
    assert!(vp.picture.current_frame().1.is_some());

    // Обрезка x, y, w, h
    let cropped = run(6, 20, &rgba("a=T,i=9,x=2,y=4,w=10,h=20"));
    assert_eq!(images(&cropped), [(0, 0, 1, 1)]);
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(2000))]

    #[test]
    fn garbage_graphics_do_not_panic(
        kind in "(_G|_D|Pq|\\]1337;File=)",
        body in "[a-zA-Z0-9=,;:#!$\\-+/]{0,80}",
        cols in 2usize..12,
    ) {
        let mut term = run(3, cols, &format!("\x1b{kind}{body}\x1b\\x"));
        term.resize(Size { rows: 2, cols: 3 });
        prop_assert!(term.cursor().col < 3);
    }
}

#[test]
fn line_images_reads_history_and_screen() {
    let mut term = run(3, 20, &rgba("a=T"));
    let anchor = term.visible_line(0);
    assert_eq!(term.line_images(anchor).len(), 1);
    term.advance(b"\r\n\n\n\n");
    assert_eq!(term.line_images(anchor).len(), 1);
    assert!(term.line_images(anchor + 1).is_empty());
    assert!(term.line_images(u64::MAX).is_empty());
}

#[test]
fn unwrapped_lines_are_clipped_and_restored() {
    let mut term = run(4, 12, "\x1b[?7labcdefghij\x1b[?7h\r\n");
    term.resize(Size { rows: 4, cols: 5 });
    let texts = |t: &Terminal| {
        t.screen()
            .rows()
            .iter()
            .map(|r| r.text())
            .collect::<Vec<_>>()
    };
    assert_eq!(texts(&term)[..2], ["abcde", ""]);
    term.resize(Size { rows: 4, cols: 12 });
    assert_eq!(texts(&term)[0], "abcdefghij");
    term.set_clip_unwrapped(false);
    term.resize(Size { rows: 4, cols: 5 });
    assert_eq!(texts(&term)[..2], ["abcde", "fghij"]);
}

// 20x6 sixel-пикселей: картинка в две колонки и одну строку
const SIXEL: &str = "\x1bPq#0;2;100;0;0#0!20~\x1b\\";

#[test]
fn text_over_sixel_removes_it_but_not_kitty() {
    let sixel = |after: &str| images(&run(6, 20, &format!("{SIXEL}{after}"))).len();
    assert_eq!(sixel(""), 1);
    assert_eq!(sixel("\x1b[1;10Hmore"), 1);
    assert_eq!(sixel("\x1b[1;2H "), 0);
    assert_eq!(sixel("\x1b[1;1H\x1b[2X"), 0);
    let kitty = run(6, 20, &format!("{}\x1b[1;1Htext", rgba("a=T,i=7")));
    assert_eq!(images(&kitty).len(), 1);
}
