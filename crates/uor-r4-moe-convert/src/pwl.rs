//! Piecewise-linear tables on uniform knots: the integer-servable stand-ins for sigmoid, SiLU and
//! DeltaNet's `exp(-exp(A_log) * softplus(u))` decay. Serving evaluates them with an index (shift
//! of a fixed-point input), two table reads and one multiply-add; the tables are built once, offline,
//! from the function they replace. Inputs beyond the knots read the end value.

use candle_core::{DType, Device, Result, Tensor};

pub struct Pwl {
    x0: f64,
    h: f64,
    n: usize,
    rows: usize,
    /// `[rows * n]`, row-major.
    table: Tensor,
}

impl Pwl {
    /// One table per row, `rows` rows, knots `x0 + i*h` for `i in 0..n`.
    pub fn build(
        x0: f64,
        h: f64,
        n: usize,
        rows: usize,
        f: impl Fn(usize, f64) -> f64,
        dev: &Device,
    ) -> Result<Self> {
        let mut v = Vec::with_capacity(rows * n);
        for r in 0..rows {
            for i in 0..n {
                v.push(f(r, x0 + h * i as f64) as f32);
            }
        }
        let table = Tensor::from_vec(v, rows * n, dev)?;
        Ok(Self {
            x0,
            h,
            n,
            rows,
            table,
        })
    }

    /// The logistic sigmoid on [-8, 8], step 1/4: maximum error about 2.5e-3.
    pub fn sigmoid(dev: &Device) -> Result<Self> {
        Self::build(-8.0, 0.25, 65, 1, |_, x| 1.0 / (1.0 + (-x).exp()), dev)
    }

    /// Per DeltaNet value head h: u -> exp(-A_h * softplus(u)) on [-16, 16], step 1/4.
    pub fn decay(a: &[f64], dev: &Device) -> Result<Self> {
        Self::build(
            -16.0,
            0.25,
            129,
            a.len(),
            |r, u| {
                let sp = if u > 20.0 { u } else { u.exp().ln_1p() };
                (-a[r] * sp).exp()
            },
            dev,
        )
    }

    /// Evaluate. With one row, any shape. With `rows` rows, the last dimension of `x` is the row.
    pub fn eval(&self, x: &Tensor) -> Result<Tensor> {
        let shape = x.shape().clone();
        let top = (self.n - 1) as f64 - 1e-4;
        let u = x.affine(1.0 / self.h, -self.x0 / self.h)?.clamp(0.0, top)?;
        let i = u.floor()?.detach();
        let frac = (&u - &i)?;
        let mut idx = i.clone();
        if self.rows > 1 {
            let last = *shape.dims().last().unwrap();
            assert_eq!(last, self.rows, "pwl rows must be the last dimension");
            let off = Tensor::arange(0u32, self.rows as u32, x.device())?
                .to_dtype(DType::F32)?
                .affine(self.n as f64, 0.0)?;
            idx = idx.broadcast_add(&off)?;
        }
        let idx = idx.flatten_all()?.to_dtype(DType::U32)?;
        let y0 = self.table.index_select(&idx, 0)?.reshape(&shape)?;
        let one = Tensor::ones_like(&idx)?;
        let y1 = self
            .table
            .index_select(&(&idx + &one)?, 0)?
            .reshape(&shape)?;
        let d = (&y1 - &y0)?;
        &y0 + (frac * d)?
    }

    /// x * sigmoid_pwl(x), the SiLU stand-in (only meaningful on the sigmoid table).
    pub fn silu(&self, x: &Tensor) -> Result<Tensor> {
        x * self.eval(x)?
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pwl_sigmoid_and_decay_are_close_to_the_functions_they_replace() {
        let dev = Device::Cpu;
        let s = Pwl::sigmoid(&dev).unwrap();
        let xs: Vec<f32> = (-1200..=1200).map(|i| i as f32 / 100.0).collect();
        let x = Tensor::from_vec(xs.clone(), xs.len(), &dev).unwrap();
        let y: Vec<f32> = s.eval(&x).unwrap().to_vec1().unwrap();
        let worst = xs
            .iter()
            .zip(&y)
            .map(|(x, y)| (1.0 / (1.0 + (-x).exp()) - y).abs())
            .fold(0f32, f32::max);
        assert!(worst < 3e-3, "sigmoid worst error {worst}");

        let a = [0.05, 2.0];
        let d = Pwl::decay(&a, &dev).unwrap();
        let us: Vec<f32> = (-60..=60).map(|i| i as f32 / 4.0 + 0.1).collect();
        let pairs: Vec<f32> = us.iter().flat_map(|u| [*u, *u]).collect();
        let x = Tensor::from_vec(pairs, (us.len(), 2), &dev).unwrap();
        let y: Vec<Vec<f32>> = d.eval(&x).unwrap().to_vec2().unwrap();
        for (u, row) in us.iter().zip(&y) {
            for (h, got) in row.iter().enumerate() {
                let sp = (*u as f64).exp().ln_1p();
                let want = (-a[h] * sp).exp() as f32;
                assert!(
                    (want - got).abs() < 0.03,
                    "decay h{h} u{u}: {want} vs {got}"
                );
            }
        }
    }
}
