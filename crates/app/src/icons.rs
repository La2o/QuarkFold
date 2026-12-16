use eframe::egui::*;

#[derive(Clone, Copy)]
pub enum Icon {
    Add,
    Extract,
    Test,
    Open,
    Bench,
    Folder,
    File,
    Box,
    Up,
    Refresh,
    Search,
    Home,
    Download,
    Screen,
    Photo,
    Drive,
    Sun,
    Moon,
    Lock,
    Parts,
}

pub fn draw(p: &Painter, center: Pos2, icon: Icon, size: f32, color: Color32) {
    let pt = |x: f32, y: f32| center + vec2(x - 12., y - 12.) * (size / 24.);
    let stroke = Stroke::new((size / 13.).max(1.4), color);
    let line = |a, b, c, d| {
        p.line_segment([pt(a, b), pt(c, d)], stroke);
    };
    let rect = |x, y, r, b| {
        p.rect_stroke(
            Rect::from_min_max(pt(x, y), pt(r, b)),
            2.,
            stroke,
            StrokeKind::Middle,
        );
    };
    let path = |points: &[(f32, f32)]| {
        for pair in points.windows(2) {
            line(pair[0].0, pair[0].1, pair[1].0, pair[1].1);
        }
    };
    use Icon::*;
    match icon {
        Parts => {
            rect(2., 4., 9., 20.);
            rect(15., 4., 22., 20.);
            for y in [4., 9., 14., 19.] {
                line(12., y, 12., y + 1.);
            }
        }
        Lock => {
            rect(4., 10., 20., 21.);
            path(&[
                (7., 10.),
                (7., 6.),
                (8., 4.),
                (10., 3.),
                (14., 3.),
                (16., 4.),
                (17., 6.),
                (17., 10.),
            ]);
            p.circle_filled(pt(12., 14.), size / 14., color);
            line(12., 14., 12., 17.);
        }
        Folder => {
            let base = if color == Color32::WHITE {
                color
            } else {
                color.gamma_multiply(0.87)
            };
            p.rect_filled(Rect::from_min_max(pt(1.5, 4.), pt(10., 12.)), 2., base);
            p.rect_filled(Rect::from_min_max(pt(1.5, 6.5), pt(22.5, 20.)), 2., base);
            p.rect_filled(Rect::from_min_max(pt(1.5, 9.), pt(22.5, 20.)), 2., color);
            p.hline(
                pt(3., 9.).x..=pt(21., 9.).x,
                pt(3., 9.).y,
                Stroke::new(1_f32, Color32::from_white_alpha(85)),
            );
        }
        Open => {
            let points = [
                (2., 19.),
                (2., 5.),
                (9., 5.),
                (11., 7.),
                (21., 7.),
                (21., 10.),
                (6., 10.),
                (2., 19.),
                (19., 19.),
                (22., 10.),
                (20., 10.),
            ];
            path(&points);
        }
        File => {
            path(&[
                (5., 2.),
                (14., 2.),
                (19., 7.),
                (19., 22.),
                (5., 22.),
                (5., 2.),
            ]);
            path(&[(14., 2.), (14., 7.), (19., 7.)]);
            line(8., 12., 16., 12.);
            line(8., 16., 14., 16.);
        }
        Box | Add => {
            path(&[
                (2., 7.),
                (12., 2.),
                (22., 7.),
                (12., 12.),
                (2., 7.),
                (2., 17.),
                (12., 22.),
            ]);
            line(7., 4.5, 17., 9.5);
            line(12., 12., 12., 22.);
            if matches!(icon, Box) {
                line(22., 7., 22., 17.);
                line(22., 17., 12., 22.);
            } else {
                line(22., 7., 22., 11.);
                line(19., 14., 19., 22.);
                line(15., 18., 23., 18.);
            }
        }
        Extract | Download => {
            path(&[(3., 14.), (3., 20.), (21., 20.), (21., 14.)]);
            line(12., 2., 12., 15.);
            path(&[(6., 9.), (12., 15.), (18., 9.)]);
        }
        Test => {
            p.circle_stroke(center, size * 0.41, stroke);
            path(&[(6.8, 12.), (10.5, 15.8), (17.5, 8.2)]);
        }
        Bench => {
            line(3., 20., 22., 20.);
            line(5., 16., 5., 11.);
            line(10., 16., 10., 5.);
            line(15., 16., 15., 9.);
            line(20., 16., 20., 2.);
        }
        Up => {
            line(12., 21., 12., 3.);
            path(&[(4., 11.), (12., 3.), (20., 11.)]);
        }
        Refresh => {
            for i in 0..25 {
                let a = (i as f32) * 0.208;
                line(
                    12. + 9. * a.cos(),
                    12. + 9. * a.sin(),
                    12. + 9. * (a + 0.208).cos(),
                    12. + 9. * (a + 0.208).sin(),
                );
            }
            path(&[(18., 1.), (18., 6.), (12., 6.)]);
        }
        Search => {
            p.circle_stroke(pt(10., 10.), size * 0.29, stroke);
            line(15., 15., 21., 21.);
        }
        Home => {
            path(&[
                (2., 11.),
                (12., 2.),
                (22., 11.),
                (19., 11.),
                (19., 21.),
                (14., 21.),
                (14., 15.),
                (10., 15.),
                (10., 21.),
                (5., 21.),
                (5., 11.),
                (2., 11.),
            ]);
        }
        Screen => {
            rect(2., 3., 22., 17.);
            line(12., 17., 12., 21.);
            line(6., 21., 18., 21.);
        }
        Drive => {
            path(&[(2., 14.), (5., 5.), (19., 5.), (22., 14.)]);
            rect(2., 14., 22., 20.);
            line(16., 17., 18., 17.);
        }
        Sun => {
            p.circle_stroke(center, size * 0.21, stroke);
            for i in 0..8 {
                let a = std::f32::consts::FRAC_PI_4 * i as f32;
                let ray = Vec2::angled(a) * size;
                p.line_segment([center + ray * 0.34, center + ray * 0.46], stroke);
            }
        }
        Moon => {
            path(&[
                (10., 2.),
                (6., 4.),
                (3., 8.),
                (2.5, 12.),
                (4., 17.),
                (8., 20.5),
                (13., 21.5),
                (18., 20.),
                (21.5, 16.),
                (17., 16.5),
                (13., 15.),
                (10., 12.),
                (8.8, 8.),
                (10., 2.),
            ]);
        }
        Photo => {
            rect(2., 3., 22., 21.);
            p.circle_stroke(pt(8., 9.), size * 0.08, stroke);
            path(&[(3., 19.), (10., 13.), (13., 16.), (17., 11.), (22., 16.)]);
        }
    }
}
