//! Filmed shots for the opening scene. The clips are free to use; their credits also stand in web/SOURCES.md.
use crate::i18n::pick;
use crate::scene::{goal_angle, goal_distance};
use crate::stage::shot_chance;

type Px = (f64, f64);

/// One shot. Points are pixels of the clip, times are seconds into it.
pub struct Shot {
    /// Name of the clip and its first picture in `web/video`.
    pub file: &'static str,
    pub size: Px,
    /// Last frame before the ball moves, and the moment it is in the net.
    pub kick: f64,
    pub end: f64,
    pub ball: Px,
    /// Goal mouth at the kick: one foot, its top corner, the other top corner, the other foot.
    pub posts: [Px; 4],
    /// Time, x and y of the ball.
    trail: &'static [(f64, f64, f64)],
    /// Place on a pitch of 105 x 68 m, attacking the goal at x = 105.
    spot: Px,
    /// Usual chance of a set piece. Shots from open play use the shot formula.
    set_piece: Option<f64>,
    name: [&'static str; 3],
    game: [&'static str; 3],
    pub source: &'static str,
    pub author: &'static str,
    pub licence: (&'static str, &'static str),
}

const BY_SA: (&str, &str) = ("CC BY-SA 4.0", "https://creativecommons.org/licenses/by-sa/4.0/");

const BY: (&str, &str) = ("CC BY 3.0", "https://creativecommons.org/licenses/by/3.0/");

/// Usual share of goals from a penalty and from a direct free kick.
const PENALTY: f64 = 0.78;
const FREE_KICK: f64 = 0.06;

pub const SHOTS: &[Shot] = &[
    Shot {
        file: "penalty",
        size: (1560., 878.),
        kick: 1.80,
        end: 2.42,
        ball: (227., 446.),
        posts: [(868., 578.), (868., 212.), (1495., 198.), (1492., 510.)],
        trail: &[(1.95, 227., 446.), (2., 371., 407.), (2.05, 475., 384.), (2.1, 623., 358.), (2.15, 721., 345.), (2.2, 876., 325.), (2.25, 997., 317.), (2.3, 1164., 306.), (2.35, 1281., 304.), (2.4, 1478., 304.)],
        spot: (94., 34.),
        set_piece: Some(PENALTY),
        name: ["The penalty.", "Der Elfmeter.", "Il rigore."],
        game: ["Toulouse against Angers, 2018", "Toulouse gegen Angers, 2018", "Tolosa contro Angers, 2018"],
        source: "https://commons.wikimedia.org/wiki/File:Penalty_Max-Alain_Gradel_(2018-04-21).ogv",
        author: "Gaillac",
        licence: BY_SA,
    },
    Shot {
        file: "freekick",
        size: (1160., 740.),
        kick: 1.77,
        end: 2.8,
        ball: (630., 630.),
        posts: [(332., 367.), (324.5, 103.5), (621.5, 95.5), (629., 325.5)],
        trail: &[(1.8, 630., 630.), (1.833, 638., 597.4), (1.867, 646.5, 524.9), (1.9, 651.6, 461.6), (1.95, 654.3, 381.1), (2.017, 651., 296.2), (2.1, 636.4, 216.7), (2.2, 606.5, 147.2), (2.317, 567.6, 99.6), (2.45, 511.4, 77.2), (2.583, 450.6, 79.2), (2.683, 404.5, 92.4), (2.8, 340.8, 118.8)],
        // Worked out from the lines on the pitch.
        spot: (93.6, 10.),
        set_piece: Some(FREE_KICK),
        name: ["Over the wall?", "Über die Mauer?", "Sopra la barriera?"],
        game: ["Samsunspor against Pendikspor, 2023", "Samsunspor gegen Pendikspor, 2023", "Samsunspor contro Pendikspor, 2023"],
        source: "https://commons.wikimedia.org/wiki/File:Samsunspor-Pendikspor_ma%C3%A7%C4%B1_(1.4.23)_Zeki_Yavru_frikik_gol%C3%BC.webm",
        author: "𐰇𐱅𐰚𐰤",
        licence: BY_SA,
    },
    Shot {
        file: "ntcham",
        size: (1280., 720.),
        kick: 1.85,
        end: 2.3,
        ball: (298.9, 410.5),
        posts: [(1083.5, 490.8), (1083.5, 299.), (1099.7, 187.), (1098.5, 359.3)],
        trail: &[(1.875, 298.9, 410.5), (1.917, 362.8, 394.), (1.958, 453.1, 371.2), (2., 539.4, 350.6), (2.042, 625.4, 331.1), (2.083, 712.7, 312.3), (2.125, 792.9, 296.1), (2.167, 875.7, 280.5), (2.208, 956.3, 265.3), (2.25, 1033.7, 251.5), (2.292, 1110., 239.)],
        spot: (94., 34.),
        set_piece: Some(PENALTY),
        name: ["Eleven metres.", "Elf Meter.", "Undici metri."],
        game: ["Samsunspor against Rizespor, 2024", "Samsunspor gegen Rizespor, 2024", "Samsunspor contro Rizespor, 2024"],
        source: "https://commons.wikimedia.org/wiki/File:Samsunspor-%C3%87aykur_Rizespor_ma%C3%A7%C4%B1_(23.2.24)_%C3%BC%C3%A7%C3%BCnc%C3%BC_gol.webm",
        author: "𐰇𐱅𐰚𐰤",
        licence: BY_SA,
    },
    Shot {
        file: "crespo",
        size: (1280., 720.),
        kick: 1.78,
        end: 2.66,
        ball: (784.4, 255.2),
        posts: [(144.1, 466.7), (140.2, 355.7), (213.3, 270.9), (217.4, 370.6)],
        trail: &[(1.8, 784.4, 255.2), (1.88, 724.5, 269.8), (1.96, 660.4, 286.9), (2.04, 593.9, 304.4), (2.12, 525.3, 323.5), (2.2, 454.7, 341.6), (2.28, 385.5, 360.), (2.36, 330.4, 375.8), (2.44, 274.7, 393.9), (2.52, 216.1, 414.7), (2.6, 156.6, 439.2), (2.64, 150.4, 439.)],
        // Worked out from the lines on the pitch.
        spot: (91.9, 49.6),
        set_piece: None,
        name: ["From this angle?", "Aus diesem Winkel?", "Da questo angolo?"],
        game: ["Galatasaray against Fenerbahçe, 2021", "Galatasaray gegen Fenerbahçe, 2021", "Galatasaray contro Fenerbahçe, 2021"],
        source: "https://commons.wikimedia.org/wiki/File:13._Haftan%C4%B1n_En_%C4%B0yi_Gol%C3%BC_(2021-22_S%C3%BCper_Lig)_-_Miguel_Crespo_(Fenerbah%C3%A7e)_-_shortened.webm",
        author: "beIN SPORTS Türkiye",
        licence: BY,
    },
];

fn say(t: &[&'static str; 3]) -> &'static str {
    pick(t[0], t[1], t[2])
}

impl Shot {
    pub fn name(&self) -> &'static str {
        say(&self.name)
    }
    pub fn game(&self) -> &'static str {
        say(&self.game)
    }
    pub fn clip(&self) -> String {
        format!("./video/{}.mp4", self.file)
    }
    pub fn poster(&self) -> String {
        format!("./video/{}.jpg", self.file)
    }
    pub fn metres(&self) -> f64 {
        goal_distance(self.spot.0, self.spot.1)
    }
    pub fn degrees(&self) -> f64 {
        goal_angle(self.spot.0, self.spot.1).to_degrees()
    }
    pub fn chance(&self) -> f64 {
        self.set_piece.unwrap_or_else(|| shot_chance(self.spot.0, self.spot.1))
    }

    /// Place of the ball, on a smooth curve through the measured points.
    fn ball_at(&self, t: f64) -> Px {
        let (p, last) = (self.trail, self.trail.len() - 1);
        let i = p.partition_point(|q| q.0 <= t).clamp(1, last);
        let (a, b) = (p[i - 1], p[i]);
        let speed = |k: usize| {
            let (before, after) = (p[k.saturating_sub(1)], p[(k + 1).min(last)]);
            let dt = after.0 - before.0;
            ((after.1 - before.1) / dt, (after.2 - before.2) / dt)
        };
        let (from, to, dt) = (speed(i - 1), speed(i), b.0 - a.0);
        let s = ((t - a.0) / dt).clamp(0., 1.);
        let (s2, s3) = (s * s, s * s * s);
        let curve = |x0: f64, v0: f64, x1: f64, v1: f64| (2. * s3 - 3. * s2 + 1.) * x0 + (s3 - 2. * s2 + s) * dt * v0 + (3. * s2 - 2. * s3) * x1 + (s3 - s2) * dt * v1;
        (curve(a.1, from.0, b.1, to.0), curve(a.2, from.1, b.2, to.1))
    }

    /// The way of the ball up to this moment of the clip.
    pub fn path(&self, t: f64) -> String {
        let start = self.trail[0].0;
        let steps = ((t - start) / 0.02).clamp(0., 80.).ceil();
        (0..=steps as u32).map(|k| {
            let (x, y) = self.ball_at(start + (t - start).max(0.) * f64::from(k) / steps.max(1.));
            format!("{}{x:.1} {y:.1}", if k == 0 { 'M' } else { 'L' })
        }).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_shot_fits_its_clip() {
        for s in SHOTS {
            let inside = |(x, y): Px| (-60. ..=s.size.0 + 60.).contains(&x) && (-60. ..=s.size.1 + 60.).contains(&y);
            assert!(s.kick < s.end && s.trail.len() > 3, "{}", s.file);
            assert!(s.trail.windows(2).all(|w| w[0].0 < w[1].0), "{}: times", s.file);
            assert!(s.trail[0].0 >= s.kick - 0.1 && s.trail[s.trail.len() - 1].0 <= s.end + 0.3, "{}: flight", s.file);
            assert!(inside(s.ball) && s.posts.iter().all(|p| inside(*p)) && s.trail.iter().all(|p| inside((p.1, p.2))), "{}: points", s.file);
            assert!((0.005..0.9).contains(&s.chance()), "{}: {}", s.file, s.chance());
        }
    }

    #[test]
    fn the_path_grows_with_the_flight() {
        let s = &SHOTS[0];
        assert_eq!(s.path(0.), "M227.0 446.0");
        assert!(s.path(2.42).ends_with("L1478.0 304.0"));
        assert!(s.path(2.1).len() < s.path(2.3).len());
        for s in SHOTS {
            for p in s.trail {
                let (x, y) = s.ball_at(p.0);
                assert!((x - p.1).abs() < 0.01 && (y - p.2).abs() < 0.01, "{}: {}", s.file, p.0);
            }
        }
    }
}
