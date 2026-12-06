// Copyright (c) 2026 Monsif biy - MNX Keyboard - see LICENSE.txt
use mnx_glass::ui::{Flex, Main, Rect, Size};

#[test]
fn column_fixed_and_fill() {
    let [a, b, c] = Flex::column(Rect::new(0.0, 0.0, 100.0, 200.0)).pad(10.0).gap(5.0).split([Size::Fixed(20.0), Size::Fill(1.0), Size::Fixed(30.0)]);
    assert_eq!((a.y, a.h), (10.0, 20.0));
    assert_eq!((b.y, b.h), (35.0, 120.0));
    assert_eq!((c.y, c.h), (160.0, 30.0));
    assert_eq!((a.x, a.w), (10.0, 80.0));
}

#[test]
fn row_space_between() {
    let r = Flex::row(Rect::new(0.0, 0.0, 100.0, 10.0)).main(Main::SpaceBetween).split_vec(&[Size::Fixed(10.0); 3]);
    assert_eq!(r[0].x, 0.0);
    assert_eq!(r[1].x, 45.0);
    assert_eq!(r[2].x, 90.0);
}
