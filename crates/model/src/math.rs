//! Small numeric helpers: random numbers, special functions and dense linear algebra.

/// xoshiro256++, seeded with splitmix64. The same seed gives the same season on every machine.
pub struct Rng {
    s: [u64; 4],
    spare: Option<f64>,
}

impl Rng {
    pub fn new(mut seed: u64) -> Self {
        let s = std::array::from_fn(|_| {
            seed = seed.wrapping_add(0x9e37_79b9_7f4a_7c15);
            let z = (seed ^ (seed >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
            let z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
            z ^ (z >> 31)
        });
        Rng { s, spare: None }
    }

    pub fn bits(&mut self) -> u64 {
        let s = &mut self.s;
        let out = s[0].wrapping_add(s[3]).rotate_left(23).wrapping_add(s[0]);
        let t = s[1] << 17;
        s[2] ^= s[0];
        s[3] ^= s[1];
        s[1] ^= s[2];
        s[0] ^= s[3];
        s[2] ^= t;
        s[3] = s[3].rotate_left(45);
        out
    }

    /// Uniform in [0, 1).
    pub fn uniform(&mut self) -> f64 {
        (self.bits() >> 11) as f64 / (1u64 << 53) as f64
    }

    /// Standard normal, by the polar method.
    pub fn normal(&mut self) -> f64 {
        if let Some(z) = self.spare.take() {
            return z;
        }
        loop {
            let (u, v) = (2. * self.uniform() - 1., 2. * self.uniform() - 1.);
            let q = u * u + v * v;
            if q > 0. && q < 1. {
                let f = (-2. * q.ln() / q).sqrt();
                self.spare = Some(v * f);
                return u * f;
            }
        }
    }

    /// Poisson count. Goal rates are small, so multiplying uniforms is quick. Large rates are split.
    pub fn poisson(&mut self, mut rate: f64) -> u32 {
        let mut n = 0;
        while rate > 0. {
            let part = rate.min(20.);
            rate -= part;
            let limit = (-part).exp();
            let mut product = self.uniform();
            while product > limit {
                n += 1;
                product *= self.uniform();
            }
        }
        n
    }
}

/// Natural log of the gamma function for positive arguments (Lanczos).
pub fn ln_gamma(x: f64) -> f64 {
    const C: [f64; 9] = [
        0.999_999_999_999_809_9, 676.520_368_121_885_1, -1_259.139_216_722_402_8, 771.323_428_777_653_1,
        -176.615_029_162_140_6, 12.507_343_278_686_905, -0.138_571_095_265_720_12, 9.984_369_578_019_572e-6, 1.505_632_735_149_311_6e-7,
    ];
    if x < 0.5 {
        return (std::f64::consts::PI / (std::f64::consts::PI * x).sin()).ln() - ln_gamma(1. - x);
    }
    let x = x - 1.;
    let t = x + 7.5;
    let sum = C[0] + (1..9).map(|i| C[i] / (x + i as f64)).sum::<f64>();
    0.5 * (2. * std::f64::consts::PI).ln() + (x + 0.5) * t.ln() - t + sum.ln()
}

/// Lower regularised incomplete gamma function P(a, x).
pub fn gamma_cdf(a: f64, x: f64) -> f64 {
    if x <= 0. {
        return 0.;
    }
    let front = (a * x.ln() - x - ln_gamma(a)).exp();
    if x < a + 1. {
        let (mut term, mut sum, mut k) = (1. / a, 1. / a, a);
        while term > sum * 1e-16 {
            k += 1.;
            term *= x / k;
            sum += term;
        }
        return front * sum;
    }
    // Continued fraction for the upper tail (Lentz).
    let mut b = x + 1. - a;
    let (mut c, mut d) = (1e300, 1. / b);
    let mut h = d;
    for i in 1..1000 {
        let an = -(i as f64) * (i as f64 - a);
        b += 2.;
        d = 1. / (an * d + b);
        c = b + an / c;
        h *= d * c;
        if (d * c - 1.).abs() < 1e-15 {
            break;
        }
    }
    1. - front * h
}

/// Quantile of a gamma distribution with this shape and scale 1.
pub fn gamma_quantile(shape: f64, q: f64) -> f64 {
    let (mut lo, mut hi) = (0., shape + 1.);
    while gamma_cdf(shape, hi) < q {
        hi *= 2.;
    }
    for _ in 0..200 {
        let mid = 0.5 * (lo + hi);
        if gamma_cdf(shape, mid) < q { lo = mid } else { hi = mid }
        if hi - lo < 1e-14 * hi {
            break;
        }
    }
    0.5 * (lo + hi)
}

/// Chance of at least `k` under a negative binomial with this shape and success probability.
pub fn nbinom_at_least(k: u32, shape: f64, p: f64) -> f64 {
    let mut pmf = p.powf(shape);
    let mut below = 0.;
    for i in 0..k {
        below += pmf;
        pmf *= (shape + i as f64) / (i + 1) as f64 * (1. - p);
    }
    (1. - below).max(0.)
}

/// Lowest point of a one-dimensional function between two bounds (golden section).
pub fn minimise(f: impl Fn(f64) -> f64, mut lo: f64, mut hi: f64) -> f64 {
    let g = (5f64.sqrt() - 1.) / 2.;
    let (mut a, mut b) = (hi - g * (hi - lo), lo + g * (hi - lo));
    let (mut fa, mut fb) = (f(a), f(b));
    while hi - lo > 1e-9 {
        if fa < fb {
            (hi, b, fb) = (b, a, fa);
            a = hi - g * (hi - lo);
            fa = f(a);
        } else {
            (lo, a, fa) = (a, b, fb);
            b = lo + g * (hi - lo);
            fb = f(b);
        }
    }
    0.5 * (lo + hi)
}

/// Square matrix, stored by rows.
#[derive(Clone)]
pub struct Matrix {
    pub n: usize,
    pub v: Vec<f64>,
}

impl std::ops::Index<(usize, usize)> for Matrix {
    type Output = f64;
    fn index(&self, (i, j): (usize, usize)) -> &f64 {
        &self.v[i * self.n + j]
    }
}
impl std::ops::IndexMut<(usize, usize)> for Matrix {
    fn index_mut(&mut self, (i, j): (usize, usize)) -> &mut f64 {
        &mut self.v[i * self.n + j]
    }
}

impl Matrix {
    pub fn zeros(n: usize) -> Self {
        Matrix { n, v: vec![0.; n * n] }
    }

    /// Lower Cholesky factor, or None if the matrix is not positive definite.
    pub fn cholesky(&self) -> Option<Matrix> {
        let n = self.n;
        let mut l = Matrix::zeros(n);
        for i in 0..n {
            for j in 0..=i {
                let dot: f64 = (0..j).map(|k| l[(i, k)] * l[(j, k)]).sum();
                let rest = self[(i, j)] - dot;
                if i == j {
                    if rest <= 0. || !rest.is_finite() {
                        return None;
                    }
                    l[(i, i)] = rest.sqrt();
                } else {
                    l[(i, j)] = rest / l[(j, j)];
                }
            }
        }
        Some(l)
    }

    /// Solves L Lᵀ x = b, where self is L.
    pub fn solve(&self, b: &[f64]) -> Vec<f64> {
        let n = self.n;
        let mut x = b.to_vec();
        for i in 0..n {
            let dot: f64 = (0..i).map(|k| self[(i, k)] * x[k]).sum();
            x[i] = (x[i] - dot) / self[(i, i)];
        }
        for i in (0..n).rev() {
            let dot: f64 = (i + 1..n).map(|k| self[(k, i)] * x[k]).sum();
            x[i] = (x[i] - dot) / self[(i, i)];
        }
        x
    }
}

pub fn round(x: f64, digits: i32) -> f64 {
    let f = 10f64.powi(digits);
    let r = (x * f).round() / f;
    if r == 0. { 0. } else { r }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn special_functions_match_known_values() {
        assert!((ln_gamma(5.) - 24f64.ln()).abs() < 1e-12);
        assert!((ln_gamma(0.5) - std::f64::consts::PI.sqrt().ln()).abs() < 1e-12);
        assert!((gamma_cdf(1., 2.) - (1. - (-2f64).exp())).abs() < 1e-13);
        assert!((gamma_cdf(3., 9.) - (1. - (-9f64).exp() * (1. + 9. + 40.5))).abs() < 1e-13);
        assert!((gamma_quantile(1., 0.9) - 10f64.ln()).abs() < 1e-10);
        // Shape 1 is geometric: P(X >= 3) = (1 - p)^3.
        assert!((nbinom_at_least(3, 1., 0.4) - 0.216).abs() < 1e-12);
    }

    #[test]
    fn random_draws_have_the_right_moments() {
        let mut rng = Rng::new(7);
        let n = 200_000;
        let z: Vec<f64> = (0..n).map(|_| rng.normal()).collect();
        let mean = z.iter().sum::<f64>() / n as f64;
        let var = z.iter().map(|x| x * x).sum::<f64>() / n as f64 - mean * mean;
        assert!(mean.abs() < 0.01 && (var - 1.).abs() < 0.02, "{mean} {var}");
        for rate in [0.3, 1.7, 45.] {
            let c: Vec<f64> = (0..n).map(|_| rng.poisson(rate) as f64).collect();
            let mean = c.iter().sum::<f64>() / n as f64;
            let var = c.iter().map(|x| x * x).sum::<f64>() / n as f64 - mean * mean;
            assert!((mean / rate - 1.).abs() < 0.02 && (var / rate - 1.).abs() < 0.03, "{rate}: {mean} {var}");
        }
    }

    #[test]
    fn cholesky_solves() {
        let m = Matrix { n: 2, v: vec![4., 2., 2., 3.] };
        let x = m.cholesky().unwrap().solve(&[2., 1.]);
        assert!((x[0] - 0.5).abs() < 1e-12 && x[1].abs() < 1e-12);
        assert!(Matrix { n: 2, v: vec![1., 2., 2., 1.] }.cholesky().is_none());
    }
}
