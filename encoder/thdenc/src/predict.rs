//! The prediction filters: the integer arithmetic a decoder runs, and the
//! design of filters for a stretch of audio.
//!
//! A decoder rebuilds every sample from a residual (our checker,
//! `tools/thdcheck/src/substream.rs`, `filter_channel`):
//!
//! ```text
//! accum  = (Σ fir_coeff[k] · output[n−1−k] + Σ iir_coeff[k] · error[n−1−k]) >> precision
//! output = (accum + residual) with the low quant_step bits cleared
//! error  = output − accum
//! ```
//!
//! The "FIR" filter works on earlier output samples, the "IIR" filter on
//! earlier prediction errors; both share one precision. The encoder runs the
//! same arithmetic on the samples it was given and sends the residual that
//! makes `output` equal the sample, which is what makes the codec lossless
//! whatever the filter is. A good filter only makes the residuals small.
//!
//! Filters are designed in floating point from the audio itself: the method of
//! least squares over the stretch the filter will be used on (the covariance
//! method of linear prediction, solved by Cholesky decomposition), and for
//! the IIR part the two-stage least-squares fit of Hannan and Rissanen (1982).
//! Both are textbook methods; nothing here follows another encoder.
//! Which of the candidates is used is decided elsewhere, by coding the audio
//! with each and counting bits.

// The matrix code below reads best with the indices of the mathematics.
#![allow(clippy::needless_range_loop)]

/// Longest FIR filter of the format.
pub(crate) const MAX_FIR: usize = 8;
/// Longest IIR filter of the format. FIR and IIR orders together may not
/// exceed [`MAX_FIR`].
pub(crate) const MAX_IIR: usize = 4;
/// Coefficients are 16-bit numbers with 8 to 15 fraction bits.
const MIN_PRECISION: u32 = 8;
const MAX_PRECISION: u32 = 15;
/// A coefficient of −32768 is not allowed, so the range is symmetric.
const COEFF_LIMIT: f64 = 32767.0;
/// Order of the long predictor whose error stands in for the unknown
/// prediction errors when an IIR filter is fitted. Orders 12 to 32 were
/// measured; the stream grows slowly with the order.
const LONG_ORDER: usize = 12;

/// One channel's prediction filter, as a decoder holds it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct Filter {
    pub fir_order: usize,
    pub iir_order: usize,
    /// Fraction bits of every coefficient (`fir_shift` and `iir_shift`).
    pub precision: u32,
    pub fir: [i32; MAX_FIR],
    pub iir: [i32; MAX_IIR],
}

/// The samples a filter looks back on, newest first.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct State {
    /// Earlier output samples.
    pub fir: [i32; MAX_FIR],
    /// Earlier prediction errors.
    pub iir: [i32; MAX_IIR],
}

/// How a list of coefficients is written: `bits` each, after dropping `shift`
/// low zero bits that all of them share.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct CoeffField {
    pub bits: u32,
    pub shift: u32,
}

/// Signed bits needed for `v`.
fn signed_width(v: i32) -> u32 {
    33 - (v ^ (v >> 31)).leading_zeros()
}

impl CoeffField {
    /// The narrowest field for `coeffs`, with at most `max_shift` bits dropped.
    pub fn of(coeffs: &[i32], max_shift: u32) -> CoeffField {
        let all = coeffs.iter().fold(0, |a, &c| a | c);
        let shift = if all == 0 { 0 } else { all.trailing_zeros().min(max_shift) };
        let bits = coeffs.iter().map(|&c| signed_width(c >> shift)).max().unwrap_or(1);
        CoeffField { bits, shift }
    }
}

impl Filter {
    /// No prediction: the residual is the sample.
    pub const NONE: Filter = Filter { fir_order: 0, iir_order: 0, precision: 0, fir: [0; MAX_FIR], iir: [0; MAX_IIR] };

    pub fn is_none(&self) -> bool {
        self.fir_order == 0 && self.iir_order == 0
    }

    pub fn fir_field(&self) -> CoeffField {
        CoeffField::of(&self.fir[..self.fir_order], 7)
    }

    pub fn iir_field(&self) -> CoeffField {
        CoeffField::of(&self.iir[..self.iir_order], 7)
    }

    /// Residuals of `x` in units of the quantiser step `q`, written to `out`.
    ///
    /// `state` is the decoder's state before the first sample and is left as
    /// it is after the last. Returns `false`, with `state` and `out` in no
    /// defined condition, when a residual does not fit the 24 bits a stream
    /// may carry. Every sample of `x` must have its low `q` bits clear.
    pub fn residuals(&self, state: &mut State, q: u32, x: &[i32], out: &mut [i32]) -> bool {
        self.try_residuals(state, q, x, out).is_ok()
    }

    /// [`Filter::residuals`], telling which sample is the first whose
    /// residual does not fit.
    pub fn try_residuals(&self, state: &mut State, q: u32, x: &[i32], out: &mut [i32]) -> Result<(), usize> {
        debug_assert_eq!(x.len(), out.len());
        let limit = 1i64 << (23 - q);
        let (fo, io) = (self.fir_order, self.iir_order);
        if fo == 0 && io == 0 {
            // accum is zero: the residual is the sample, the error too.
            for (o, &s) in out.iter_mut().zip(x) {
                *o = s >> q;
            }
            let (n, old) = (x.len(), *state);
            for k in 0..MAX_FIR {
                state.fir[k] = if k < n { x[n - 1 - k] } else { old.fir[k - n] };
            }
            for k in 0..MAX_IIR {
                state.iir[k] = if k < n { x[n - 1 - k] } else { old.iir[k - n] };
            }
            return Ok(());
        }
        let mut fir = state.fir;
        let mut iir = state.iir;
        for (n, (o, &s)) in out.iter_mut().zip(x).enumerate() {
            let mut accum = 0i64;
            for k in 0..fo {
                accum += i64::from(fir[k]) * i64::from(self.fir[k]);
            }
            for k in 0..io {
                accum += i64::from(iir[k]) * i64::from(self.iir[k]);
            }
            accum >>= self.precision;
            let unit = i64::from(s >> q) - (accum >> q);
            if unit < -limit || unit >= limit {
                return Err(n);
            }
            debug_assert_eq!(((accum + (unit << q)) as i32) & -(1i32 << q), s);
            *o = unit as i32;
            fir.copy_within(0..MAX_FIR - 1, 1);
            fir[0] = s;
            iir.copy_within(0..MAX_IIR - 1, 1);
            iir[0] = (i64::from(s) - accum) as i32;
        }
        state.fir = fir;
        state.iir = iir;
        Ok(())
    }

    /// A filter from quantised coefficients. Zero coefficients at the far
    /// end make a shorter filter; `None` when nothing is left.
    fn from_coeffs(fir: &[i32], iir: &[i32], precision: u32) -> Option<Filter> {
        let mut f = Filter { precision, ..Filter::NONE };
        f.fir[..fir.len()].copy_from_slice(fir);
        f.iir[..iir.len()].copy_from_slice(iir);
        f.fir_order = fir.len() - fir.iter().rev().take_while(|&&c| c == 0).count();
        f.iir_order = iir.len() - iir.iter().rev().take_while(|&&c| c == 0).count();
        (!f.is_none()).then_some(f)
    }

    /// The two predictors that carry on a level and a straight line: the
    /// last sample, and twice the last less the one before. A least-squares
    /// design comes close to them on such audio but not onto them when the
    /// stretch it is made on has a jump in it, and close is not enough at
    /// full scale: 1 % off the last sample is 16 bits of residual.
    pub fn steady() -> [Filter; 2] {
        let one = 1 << MIN_PRECISION;
        let filter = |fir: &[i32]| Filter::from_coeffs(fir, &[], MIN_PRECISION).unwrap_or(Filter::NONE);
        [filter(&[one]), filter(&[2 * one, -one])]
    }

    /// The finest precision the coefficients fit, 8 at least.
    fn finest_precision(fir: &[f64], iir: &[f64]) -> Option<u32> {
        let peak = fir.iter().chain(iir).fold(0f64, |m, c| m.max(c.abs()));
        (MIN_PRECISION..=MAX_PRECISION).rev().find(|&p| (peak * f64::from(1u32 << p)).round() <= COEFF_LIMIT)
    }

    /// Whether the encoder's side of the IIR filter is stable: the error
    /// feeds back through `1 + Σ iir[k] z^−k`, whose roots must lie inside
    /// the unit circle or the residuals grow without bound. Tested with the
    /// step-down recursion on the quantised coefficients.
    fn error_feedback_is_stable(&self) -> bool {
        let scale = f64::from(1u32 << self.precision);
        let mut a: Vec<f64> = self.iir[..self.iir_order].iter().map(|&c| f64::from(c) / scale).collect();
        while let Some(&k) = a.last() {
            if k.abs() >= 0.999 {
                return false;
            }
            let m = a.len() - 1;
            let d = 1.0 - k * k;
            a = (0..m).map(|i| (a[i] - k * a[m - 1 - i]) / d).collect();
        }
        true
    }
}

/// Lower triangle of the Cholesky factor of the leading part of a symmetric
/// matrix, as far as it is safely positive definite. Returns the factor and
/// how many rows of it are valid.
fn cholesky<const N: usize>(m: &[[f64; N]; N], size: usize) -> ([[f64; N]; N], usize) {
    let mut l = [[0f64; N]; N];
    for j in 0..size {
        let mut d = m[j][j];
        for k in 0..j {
            d -= l[j][k] * l[j][k];
        }
        // A pivot this small is rounding noise: the column adds nothing the
        // earlier ones did not already explain.
        if d.is_nan() || d <= m[j][j] * 1e-13 || d <= 0.0 {
            return (l, j);
        }
        l[j][j] = d.sqrt();
        for i in j + 1..size {
            let mut s = m[i][j];
            for k in 0..j {
                s -= l[i][k] * l[j][k];
            }
            l[i][j] = s / l[j][j];
        }
    }
    (l, size)
}

/// Solve `L y = r` for the first `size` rows.
fn forward<const N: usize>(l: &[[f64; N]; N], r: &[f64; N], size: usize) -> [f64; N] {
    let mut y = [0f64; N];
    for i in 0..size {
        let mut s = r[i];
        for k in 0..i {
            s -= l[i][k] * y[k];
        }
        y[i] = s / l[i][i];
    }
    y
}

/// Solve `Lᵀ a = y` for the first `size` rows.
fn backward<const N: usize>(l: &[[f64; N]; N], y: &[f64; N], size: usize) -> [f64; N] {
    let mut a = [0f64; N];
    for i in (0..size).rev() {
        let mut s = y[i];
        for k in i + 1..size {
            s -= l[k][i] * a[k];
        }
        a[i] = s / l[i][i];
    }
    a
}

/// Coefficients with `precision` fraction bits for the least-squares problem
/// `m a = r` of `size` unknowns, whose Cholesky factor is `l`.
///
/// Rounding every coefficient of the exact solution on its own throws away
/// accuracy the format could keep: a pure tone is predicted by "twice the
/// cosine times the last sample minus the one before", and with 14 fraction
/// bits the rounded cosine alone leaves an error 15 bits below the signal.
/// Instead the last coefficient is rounded and fixed, the problem is solved
/// again for the others with that one in place, and so on to the first, so
/// the coefficients still free absorb what each rounding cost. The leading
/// part of `l` is the factor of every smaller problem, which makes each
/// further solution two substitutions.
///
/// `None` when a coefficient does not fit 16 bits at this precision.
fn round_and_refit<const N: usize>(
    m: &[[f64; N]; N],
    r: &[f64; N],
    l: &[[f64; N]; N],
    size: usize,
    precision: u32,
) -> Option<[i32; N]> {
    let scale = f64::from(1u32 << precision);
    let mut coeffs = [0i32; N];
    let mut rhs = *r;
    for free in (1..=size).rev() {
        let a = backward(l, &forward(l, &rhs, free), free);
        let c = (a[free - 1] * scale).round();
        if c.is_nan() || c.abs() > COEFF_LIMIT {
            return None;
        }
        coeffs[free - 1] = c as i32;
        for (slot, row) in rhs.iter_mut().zip(m).take(free - 1) {
            *slot -= row[free - 1] * (c / scale);
        }
    }
    Some(coeffs)
}

/// Sample `n − lag` of the channel, zero before the restart point: a decoder
/// that starts at the restart header has no earlier samples either.
#[inline]
fn past(x: &[f64], n: usize, lag: usize) -> f64 {
    if n >= lag {
        x[n - lag]
    } else {
        0.0
    }
}

/// Least-squares predictors of orders 1 to `M − 1` for `x[from..to]`, each
/// from the samples before it (`x` starts at the restart point).
///
/// Returns, per order, the coefficients and the sum of squared errors left;
/// index 0 is "no prediction". `orders` is how many orders are usable.
pub(crate) struct Fit<const M: usize> {
    pub coeffs: [[f64; M]; M],
    pub error: [f64; M],
    pub orders: usize,
    /// The normal equations `m a = r` and the Cholesky factor of `m`.
    m: [[f64; M]; M],
    r: [f64; M],
    l: [[f64; M]; M],
}

pub(crate) fn fit<const M: usize>(x: &[f64], from: usize, to: usize) -> Fit<M> {
    // phi[i][j] = Σ x[n−i] · x[n−j]; lag 0 is the sample being predicted.
    let mut phi = [[0f64; M]; M];
    let mut v = [0f64; M];
    for n in from..to {
        for (lag, slot) in v.iter_mut().enumerate() {
            *slot = past(x, n, lag);
        }
        for i in 0..M {
            for j in 0..=i {
                phi[i][j] += v[i] * v[j];
            }
        }
    }
    let mut m = [[0f64; M]; M];
    let mut r = [0f64; M];
    for i in 1..M {
        r[i - 1] = phi[i][0];
        for j in 1..=i {
            m[i - 1][j - 1] = phi[i][j];
            m[j - 1][i - 1] = phi[i][j];
        }
        // A trace of white noise (120 dB down). A pure tone is predicted
        // exactly by two coefficients and would end the factorisation there;
        // with this the higher orders stay solvable, and their spare
        // coefficients are what round_and_refit needs to absorb the rounding
        // of the others. On tones this is worth about two bits per sample.
        m[i - 1][i - 1] *= 1.0 + 1e-12;
    }
    let (l, orders) = cholesky(&m, M - 1);
    let y = forward(&l, &r, orders);
    let mut out = Fit { coeffs: [[0f64; M]; M], error: [phi[0][0]; M], orders, m, r, l };
    for order in 1..=orders {
        out.coeffs[order] = backward(&l, &y, order);
        out.error[order] = (out.error[order - 1] - y[order - 1] * y[order - 1]).max(0.0);
    }
    out
}

impl Fit<{ MAX_FIR + 1 }> {
    /// The predictor of the highest order as a filter a decoder can run, at
    /// the finest precision its coefficients fit. `None` when there is
    /// nothing to predict.
    pub(crate) fn filter(&self) -> Option<Filter> {
        let order = self.orders;
        let precision = Filter::finest_precision(&self.coeffs[order][..order], &[])?;
        let rounded = round_and_refit(&self.m, &self.r, &self.l, order, precision)?;
        Filter::from_coeffs(&rounded[..order], &[], precision)
    }
}

/// Candidate filters for the samples `x[from..to]` of one channel.
///
/// `x` holds the channel from the restart point on, already divided by its
/// quantiser step (the filters are linear, so the step does not matter to
/// their design). The list is short and unordered; the caller codes the
/// audio with each and keeps the cheapest.
pub(crate) fn candidates(x: &[f64], from: usize, to: usize, with_iir: bool) -> Vec<Filter> {
    let mut list: Vec<Filter> = Vec::with_capacity(8);
    let add = |list: &mut Vec<Filter>, f: Option<Filter>| {
        if let Some(f) = f {
            if !list.contains(&f) {
                list.push(f);
            }
        }
    };
    let n = (to - from) as f64;
    let short: Fit<{ MAX_FIR + 1 }> = fit(x, from, to);
    if short.orders == 0 || short.error[0] <= 0.0 {
        return list;
    }

    // The order that should cost least: half a bit per halving of the error
    // energy for every sample, against the bits of one more coefficient.
    let estimate = |order: usize| 0.5 * n * (short.error[order] / n + 1e-3).log2() + 14.0 * order as f64;
    let likely = (1..=short.orders).min_by(|&a, &b| estimate(a).total_cmp(&estimate(b))).unwrap_or(1);
    for order in [likely, short.orders] {
        let c = &short.coeffs[order][..order];
        if let Some(finest) = Filter::finest_precision(c, &[]) {
            // Coarser coefficients take fewer bits to send and predict a
            // little worse; which matters more depends on the audio.
            for precision in [finest, finest.saturating_sub(3).max(MIN_PRECISION), MIN_PRECISION] {
                let rounded = round_and_refit(&short.m, &short.r, &short.l, order, precision);
                add(&mut list, rounded.and_then(|c| Filter::from_coeffs(&c[..order], &[], precision)));
            }
        }
    }

    if with_iir && to - from > 4 * LONG_ORDER {
        // Stage 1: the error of a long predictor estimates the innovation.
        // The least-squares fit again: the cheaper autocorrelation method
        // loses most of what the IIR part gains
        // (docs/research/step2-lossless-coding.md §4).
        let long: Fit<{ LONG_ORDER + 1 }> = fit(x, from, to);
        if long.orders >= MAX_FIR {
            let c = &long.coeffs[long.orders];
            let lead = MAX_IIR.min(from);
            let innovation: Vec<f64> = (from - lead..to)
                .map(|n| x[n] - (0..long.orders).map(|k| c[k] * past(x, n, k + 1)).sum::<f64>())
                .collect();
            let e =
                |n: usize, lag: usize| if n >= from - lead + lag { innovation[n - lag - (from - lead)] } else { 0.0 };
            // Stage 2: regress each sample on earlier samples and earlier
            // innovations together.
            for (p, q) in [(7usize, 1usize), (6, 2), (4, 2)] {
                const K: usize = MAX_FIR;
                let mut m = [[0f64; K]; K];
                let mut r = [0f64; K];
                let mut v = [0f64; K];
                for n in from..to {
                    for (k, slot) in v.iter_mut().enumerate().take(p + q) {
                        *slot = if k < p { past(x, n, k + 1) } else { e(n, k - p + 1) };
                    }
                    for i in 0..p + q {
                        r[i] += v[i] * x[n];
                        for j in 0..=i {
                            m[i][j] += v[i] * v[j];
                        }
                    }
                }
                for i in 0..p + q {
                    for j in 0..i {
                        m[j][i] = m[i][j];
                    }
                }
                let (l, size) = cholesky(&m, p + q);
                if size < p + q {
                    continue;
                }
                let a = backward(&l, &forward(&l, &r, size), size);
                let (fir, iir) = a[..p + q].split_at(p);
                if let Some(finest) = Filter::finest_precision(fir, iir) {
                    for precision in [finest, finest.saturating_sub(3).max(MIN_PRECISION)] {
                        let rounded = round_and_refit(&m, &r, &l, size, precision);
                        let f = rounded.and_then(|c| Filter::from_coeffs(&c[..p], &c[p..p + q], precision));
                        if f.is_some_and(|f| f.iir_order > 0 && f.error_feedback_is_stable()) {
                            add(&mut list, f);
                        }
                    }
                }
            }
        }
    }
    list
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The decoder's side, written from the rule at the top of this file.
    fn decode(f: &Filter, state: &mut State, q: u32, units: &[i32]) -> Vec<i32> {
        let mask = -(1i32 << q);
        units
            .iter()
            .map(|&u| {
                let mut accum = 0i64;
                for k in 0..f.fir_order {
                    accum += i64::from(state.fir[k]) * i64::from(f.fir[k]);
                }
                for k in 0..f.iir_order {
                    accum += i64::from(state.iir[k]) * i64::from(f.iir[k]);
                }
                accum >>= f.precision;
                let result = ((accum + (i64::from(u) << q)) as i32) & mask;
                state.fir.copy_within(0..7, 1);
                state.fir[0] = result;
                state.iir.copy_within(0..3, 1);
                state.iir[0] = (i64::from(result) - accum) as i32;
                result
            })
            .collect()
    }

    fn tone(len: usize, q: u32) -> Vec<i32> {
        (0..len)
            .map(|n| {
                let t = n as f64;
                let v = 900_000.0 * (t * 0.031).sin() + 200_000.0 * (t * 0.37).sin() + ((n * 7919) % 257) as f64;
                (v as i32) >> q << q
            })
            .collect()
    }

    #[test]
    fn the_decoder_gets_every_sample_back() {
        for q in [0, 3, 8] {
            let x = tone(2000, q);
            let real: Vec<f64> = x.iter().map(|&s| f64::from(s >> q)).collect();
            let mut filters = candidates(&real, 8, 648, true);
            assert!(filters.iter().any(|f| f.iir_order > 0), "an IIR candidate");
            assert!(filters.iter().any(|f| f.iir_order == 0 && f.fir_order > 0), "a FIR candidate");
            filters.push(Filter::NONE);
            for f in filters {
                // Uneven blocks, with the state carried from one to the next.
                let (mut enc, mut dec) = (State::default(), State::default());
                let mut pos = 0;
                for len in [8, 32, 40, 1, 919, 1000] {
                    let mut units = vec![0; len];
                    assert!(f.residuals(&mut enc, q, &x[pos..pos + len], &mut units), "{f:?}");
                    assert_eq!(decode(&f, &mut dec, q, &units), x[pos..pos + len], "{f:?}");
                    assert_eq!((enc.fir, enc.iir), (dec.fir, dec.iir));
                    pos += len;
                }
            }
        }
    }

    #[test]
    fn a_fitted_filter_shrinks_a_predictable_signal() {
        let x = tone(1300, 0);
        let real: Vec<f64> = x.iter().map(|&s| f64::from(s)).collect();
        let energy = |f: &Filter| {
            let mut units = vec![0; 1292];
            assert!(f.residuals(&mut State::default(), 0, &x[8..], &mut units));
            units[8..].iter().map(|&u| f64::from(u) * f64::from(u)).sum::<f64>()
        };
        let plain = energy(&Filter::NONE);
        let best = candidates(&real, 8, 1300, false).iter().map(energy).fold(f64::MAX, f64::min);
        assert!(best < plain / 1e6, "{best} against {plain}");
    }

    #[test]
    fn silence_and_a_constant_have_no_or_a_short_filter() {
        assert!(candidates(&[0.0; 400], 8, 400, true).is_empty());
        // A constant is predicted by the sample before it, coefficient 1.
        let c = candidates(&[1000.0; 400], 8, 400, false);
        assert!(c.iter().any(|f| f.fir_order == 1 && f.fir[0] == 1 << f.precision), "{c:?}");
    }

    #[test]
    fn a_residual_that_does_not_fit_is_refused() {
        // Predicting "the sample before, doubled" from full-scale extremes.
        let f = Filter { fir_order: 1, precision: 14, fir: [-32767, 0, 0, 0, 0, 0, 0, 0], ..Filter::NONE };
        let x = [8_388_607, 8_388_607, 8_388_607];
        assert!(!f.residuals(&mut State::default(), 0, &x, &mut [0; 3]));
    }

    #[test]
    fn coefficient_fields_drop_shared_low_zeros() {
        assert_eq!(CoeffField::of(&[256, -512, 768], 7), CoeffField { bits: 4, shift: 7 });
        assert_eq!(CoeffField::of(&[1, -1], 7), CoeffField { bits: 2, shift: 0 });
        assert_eq!(CoeffField::of(&[32767, -32767], 7), CoeffField { bits: 16, shift: 0 });
        assert_eq!(CoeffField::of(&[0, 0], 7), CoeffField { bits: 1, shift: 0 });
    }
}
