//! Восстановление коэффициентов по значениям на аффинных точках кривой.

use gf_linalg::{EnumerableField, FieldElement, LinalgError, Matrix, Vector};

use crate::{BivariatePolynomial, HermiteCode, HermiteError};

pub(crate) fn recover_message<F: EnumerableField>(
    code: &HermiteCode<F>,
    word: &[F],
) -> Result<Vec<F>, HermiteError> {
    if word.iter().all(|&symbol| symbol.is_zero()) {
        return Ok(vec![F::zero(); code.message_len()]);
    }
    let q = code.q() as usize;
    let mut x_values = Vec::with_capacity(q * q);
    let mut y_coefficients = Vec::with_capacity(q * q);

    // По одному x есть q разных y. Сначала интерполируем по y на каждом
    // таком наборе, затем интерполируем каждый коэффициент по всем x.
    for (points, values) in code.points().chunks_exact(q).zip(word.chunks_exact(q)) {
        x_values.push(points[0].0);
        let y_values: Vec<_> = points.iter().map(|&(_, y)| y).collect();
        let inverse = vandermonde(&y_values)?.try_inverse()?;
        y_coefficients.push(inverse.try_mul_vector(&Vector::new(values.to_vec()))?);
    }

    let inverse = vandermonde(&x_values)?.try_inverse()?;
    let mut terms = Vec::new();
    for b in 0..q {
        let values = Vector::new(y_coefficients.iter().map(|row| row.as_slice()[b]).collect());
        let coefficients = inverse.try_mul_vector(&values)?;
        terms.extend(
            coefficients
                .as_slice()
                .iter()
                .enumerate()
                .map(|(a, &coefficient)| ((a as u32, b as u32), coefficient)),
        );
    }

    // Интерполяция даёт базис со степенью по y меньше q. Кодер использует
    // базис со степенью по x не больше q.
    let polynomial =
        BivariatePolynomial::try_from_terms(terms)?.reduce_hermitian(code.q(), None)?;
    Ok(code
        .message_basis()
        .iter()
        .map(|&monomial| polynomial.coefficient(monomial))
        .collect())
}

fn vandermonde<F: FieldElement>(points: &[F]) -> Result<Matrix<F>, LinalgError> {
    let size = points.len();
    let data = points
        .iter()
        .flat_map(|&point| {
            let mut power = F::one();
            (0..size).map(move |_| {
                let value = power;
                power = power * point;
                value
            })
        })
        .collect();
    Matrix::try_new(size, size, data)
}
