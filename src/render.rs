//! Vector-drawn chess pieces: no image or font assets needed.
//!
//! Each piece is a union of convex shapes in a unit square (y grows down).
//! It is drawn in two passes: thick outlines first, then fills on top, which
//! leaves a clean outline around the whole silhouette.

use crate::board::{Color as Side, Kind, Piece};
use macroquad::prelude::*;

enum Shape {
    Circle(f32, f32, f32),
    Poly(&'static [(f32, f32)]),
}

enum Detail {
    Line(f32, f32, f32, f32),
    Dot(f32, f32, f32),
}

use Shape::{Circle, Poly};

const BASE: Shape = Poly(&[(0.22, 0.80), (0.78, 0.80), (0.78, 0.89), (0.22, 0.89)]);

const PAWN: &[Shape] = &[
    BASE,
    Poly(&[(0.33, 0.81), (0.67, 0.81), (0.56, 0.48), (0.44, 0.48)]),
    Poly(&[(0.36, 0.47), (0.64, 0.47), (0.64, 0.53), (0.36, 0.53)]),
    Circle(0.5, 0.36, 0.13),
];

const ROOK: &[Shape] = &[
    BASE,
    Poly(&[(0.30, 0.81), (0.70, 0.81), (0.66, 0.38), (0.34, 0.38)]),
    Poly(&[(0.27, 0.29), (0.73, 0.29), (0.73, 0.40), (0.27, 0.40)]),
    Poly(&[(0.27, 0.17), (0.37, 0.17), (0.37, 0.30), (0.27, 0.30)]),
    Poly(&[(0.45, 0.17), (0.55, 0.17), (0.55, 0.30), (0.45, 0.30)]),
    Poly(&[(0.63, 0.17), (0.73, 0.17), (0.73, 0.30), (0.63, 0.30)]),
];

const KNIGHT: &[Shape] = &[
    BASE,
    // Neck and chest.
    Poly(&[(0.30, 0.81), (0.72, 0.81), (0.68, 0.40), (0.52, 0.24), (0.40, 0.40)]),
    // Head and muzzle.
    Poly(&[(0.52, 0.22), (0.60, 0.32), (0.40, 0.54), (0.22, 0.50), (0.20, 0.42), (0.40, 0.26)]),
    // Ear.
    Poly(&[(0.46, 0.26), (0.56, 0.24), (0.54, 0.12)]),
];

const BISHOP: &[Shape] = &[
    BASE,
    Poly(&[(0.34, 0.81), (0.66, 0.81), (0.56, 0.52), (0.44, 0.52)]),
    Poly(&[(0.37, 0.50), (0.63, 0.50), (0.63, 0.56), (0.37, 0.56)]),
    Circle(0.5, 0.39, 0.14),
    Poly(&[(0.38, 0.33), (0.62, 0.33), (0.5, 0.17)]),
    Circle(0.5, 0.15, 0.05),
];

const QUEEN: &[Shape] = &[
    BASE,
    Poly(&[(0.30, 0.81), (0.70, 0.81), (0.60, 0.48), (0.40, 0.48)]),
    Poly(&[(0.33, 0.42), (0.67, 0.42), (0.69, 0.51), (0.31, 0.51)]),
    Poly(&[(0.29, 0.47), (0.41, 0.47), (0.22, 0.24)]),
    Poly(&[(0.36, 0.47), (0.48, 0.47), (0.36, 0.19)]),
    Poly(&[(0.44, 0.47), (0.56, 0.47), (0.50, 0.16)]),
    Poly(&[(0.52, 0.47), (0.64, 0.47), (0.64, 0.19)]),
    Poly(&[(0.59, 0.47), (0.71, 0.47), (0.78, 0.24)]),
    Circle(0.22, 0.24, 0.045),
    Circle(0.36, 0.19, 0.045),
    Circle(0.50, 0.16, 0.045),
    Circle(0.64, 0.19, 0.045),
    Circle(0.78, 0.24, 0.045),
];

const KING: &[Shape] = &[
    BASE,
    Poly(&[(0.30, 0.81), (0.70, 0.81), (0.62, 0.44), (0.38, 0.44)]),
    Poly(&[(0.29, 0.30), (0.71, 0.30), (0.67, 0.46), (0.33, 0.46)]),
    Poly(&[(0.46, 0.08), (0.54, 0.08), (0.54, 0.31), (0.46, 0.31)]),
    Poly(&[(0.39, 0.14), (0.61, 0.14), (0.61, 0.21), (0.39, 0.21)]),
];

fn shapes(kind: Kind) -> (&'static [Shape], &'static [Detail]) {
    match kind {
        Kind::Pawn => (PAWN, &[]),
        Kind::Knight => (KNIGHT, &[Detail::Dot(0.40, 0.34, 0.028), Detail::Line(0.27, 0.47, 0.33, 0.46)]),
        Kind::Bishop => (BISHOP, &[Detail::Line(0.5, 0.31, 0.5, 0.45), Detail::Line(0.44, 0.38, 0.56, 0.38)]),
        Kind::Rook => (ROOK, &[Detail::Line(0.34, 0.45, 0.66, 0.45)]),
        Kind::Queen => (QUEEN, &[Detail::Line(0.38, 0.62, 0.62, 0.62)]),
        Kind::King => (KING, &[Detail::Line(0.36, 0.40, 0.64, 0.40)]),
    }
}

/// Draws `piece` filling the square whose top-left corner is (x, y).
/// A hidden piece: a plain grey silhouette that shows something stands on
/// the square, but not what.
pub fn draw_shadow(x: f32, y: f32, size: f32) {
    let cx = x + size / 2.0;
    let color = Color::new(0.30, 0.30, 0.34, 0.85);
    // The parts don't overlap, so the translucent color stays even.
    draw_circle(cx, y + 0.34 * size, 0.12 * size, color);
    draw_triangle(vec2(cx, y + 0.47 * size), vec2(cx - 0.20 * size, y + 0.76 * size), vec2(cx + 0.20 * size, y + 0.76 * size), color);
    draw_rectangle(x + 0.22 * size, y + 0.77 * size, 0.56 * size, 0.10 * size, color);
}

pub fn draw_piece(piece: Piece, x: f32, y: f32, size: f32) {
    let (fill, outline, detail) = match piece.color {
        Side::White => (Color::from_rgba(250, 248, 240, 255), Color::from_rgba(25, 25, 25, 255), Color::from_rgba(40, 40, 40, 255)),
        Side::Black => (Color::from_rgba(45, 45, 50, 255), Color::from_rgba(10, 10, 10, 255), Color::from_rgba(210, 210, 210, 255)),
    };
    let (body, details) = shapes(piece.kind);
    let pt = |(px, py): (f32, f32)| vec2(x + px * size, y + py * size);
    let t = (size * 0.035).max(1.5);

    for shape in body {
        match *shape {
            Circle(cx, cy, r) => draw_circle(x + cx * size, y + cy * size, r * size + t, outline),
            Poly(pts) => {
                for i in 0..pts.len() {
                    let (a, b) = (pt(pts[i]), pt(pts[(i + 1) % pts.len()]));
                    draw_line(a.x, a.y, b.x, b.y, 2.0 * t, outline);
                    draw_circle(a.x, a.y, t, outline);
                }
            }
        }
    }
    for shape in body {
        match *shape {
            Circle(cx, cy, r) => draw_circle(x + cx * size, y + cy * size, r * size, fill),
            Poly(pts) => {
                for i in 1..pts.len() - 1 {
                    draw_triangle(pt(pts[0]), pt(pts[i]), pt(pts[i + 1]), fill);
                }
            }
        }
    }
    for d in details {
        match *d {
            Detail::Line(x1, y1, x2, y2) => {
                let (a, b) = (pt((x1, y1)), pt((x2, y2)));
                draw_line(a.x, a.y, b.x, b.y, t * 0.9, detail);
            }
            Detail::Dot(cx, cy, r) => draw_circle(x + cx * size, y + cy * size, r * size, detail),
        }
    }
}
