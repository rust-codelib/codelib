//! Модифицированное ключевое уравнение для локатора ошибок.

use std::collections::BTreeMap;

use gf_linalg::EnumerableField;

use crate::configurator::{basis, pole_order};
use crate::{BivariatePolynomial, HermiteCode, HermiteError};

struct KeyPair<F: EnumerableField> {
    locator: BivariatePolynomial<F>,
    remainder: BivariatePolynomial<F>,
    remainder_order: Option<u32>,
}

pub(crate) fn find_locator<F: EnumerableField, T>(
    code: &HermiteCode<F>,
    syndrome: &[F],
    radius: usize,
    mut check_locator: impl FnMut(usize, &BivariatePolynomial<F>) -> Result<Option<T>, HermiteError>,
) -> Result<Option<T>, HermiteError> {
    let q = code.q();
    let m_dual = code.dual_order();
    let max_y = m_dual / (q + 1);
    let offset = q * q + (q + 1) * max_y - m_dual - 1;
    let modified_syndrome = BivariatePolynomial::try_from_terms(
        code.check_basis()
            .iter()
            .zip(syndrome)
            .map(|(&(a, b), &value)| ((q - a, max_y - b), value)),
    )?;

    // Первые radius + 1 мономов дают пространство, в котором существует
    // ненулевой локатор для любого набора из не более radius точек.
    let locator_bound = radius as u32 + q * (q - 1) / 2;
    let mut pairs: Vec<KeyPair<F>> = Vec::new();
    let mut pivots = BTreeMap::new();

    for (index, monomial) in basis(q, locator_bound)
        .into_iter()
        .take(radius + 1)
        .enumerate()
    {
        let mut locator = BivariatePolynomial::try_from_terms([(monomial, F::one())])?;
        let mut remainder = modified_syndrome
            .try_mul(&locator)?
            .reduce_hermitian(q, Some(max_y))?;

        // Устраняем совпадающие старшие члены, сохраняя равенство
        // remainder = locator * modified_syndrome по модулю y^(max_y + 1).
        // Уменьшается только остаток, старший член локатора остаётся monomial.
        let remainder_order = loop {
            let Some((leading, coefficient)) = remainder.leading_term((q, q + 1)) else {
                break None;
            };
            let Some(&previous_index) = pivots.get(&leading) else {
                pivots.insert(leading, index);
                break Some(pole_order(q, leading));
            };
            let previous: &KeyPair<F> = &pairs[previous_index];
            let scale = coefficient * previous.remainder.coefficient(leading).inv();
            remainder = remainder.try_sub(&previous.remainder.scale(scale))?;
            locator = locator.try_sub(&previous.locator.scale(scale))?;
        };

        pairs.push(KeyPair {
            locator,
            remainder,
            remainder_order,
        });
        let limit = pole_order(q, monomial) + offset;
        let admissible =
            |pair: &KeyPair<F>| pair.remainder_order.map_or(true, |order| order <= limit);
        let current = &pairs[index];
        if !admissible(current) {
            continue;
        }

        // Ненулевые остатки имеют разные старшие порядки. Поэтому в решение
        // входят только пары с остатками в пределах limit (включая нулевые).
        let previous: Vec<_> = pairs[..index]
            .iter()
            .filter(|pair| admissible(pair))
            .collect();
        let correction = find_combination(previous.len(), |coefficients: &[F]| {
            let mut candidate = current.locator.clone();
            for (pair, &coefficient) in previous.iter().zip(coefficients) {
                if !coefficient.is_zero() {
                    candidate = candidate.try_add(&pair.locator.scale(coefficient))?;
                }
            }
            check_locator(index, &candidate)
        })?;
        if correction.is_some() {
            return Ok(correction);
        }
    }
    Ok(None)
}

pub(crate) fn find_combination<F: EnumerableField, T>(
    dimension: usize,
    mut check: impl FnMut(&[F]) -> Result<Option<T>, HermiteError>,
) -> Result<Option<T>, HermiteError> {
    if dimension == 0 {
        return check(&[]);
    }
    let order = F::order() as u64;
    let mut digits = vec![0; dimension];
    let mut coefficients = vec![F::zero(); dimension];
    loop {
        if let Some(result) = check(&coefficients)? {
            return Ok(Some(result));
        }
        let Some(index) = digits.iter().rposition(|&digit| digit + 1 < order) else {
            return Ok(None);
        };
        digits[index] += 1;
        coefficients[index] =
            F::from_index(digits[index]).ok_or(HermiteError::InvalidFieldEnumeration)?;
        digits[index + 1..].fill(0);
        coefficients[index + 1..].fill(F::zero());
    }
}
