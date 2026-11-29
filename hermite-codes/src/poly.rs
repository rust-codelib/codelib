use std::collections::{btree_map::Entry, BTreeMap};
use std::fmt;
use std::mem::size_of;

use gf_linalg::{FieldElement, MAX_POLYNOMIAL_BYTES};

/// Показатели степеней `(a, b)` монома `x^a y^b`.
pub type Exponents = (u32, u32);

/// Ошибка создания или преобразования многочлена.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PolynomialError {
    /// Показатель степени не помещается в `u32`.
    ExponentOverflow,
    /// Объём коэффициентов результата превышает [`MAX_POLYNOMIAL_BYTES`].
    CoefficientLimitExceeded,
    /// Параметр `q` меньше двух или `q + 1` не помещается в `u32`.
    InvalidCurveParameter,
}

impl fmt::Display for PolynomialError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::ExponentOverflow => "показатель степени не помещается в u32",
            Self::CoefficientLimitExceeded => "превышен предел объёма коэффициентов",
            Self::InvalidCurveParameter => "недопустимый параметр эрмитовой кривой q",
        })
    }
}

impl std::error::Error for PolynomialError {}

/// Разреженный многочлен от двух переменных над полем `F`.
///
/// Каждый моном хранится один раз, нулевые коэффициенты опускаются.
/// Предел [`MAX_POLYNOMIAL_BYTES`] учитывает только хранимые коэффициенты.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BivariatePolynomial<F: FieldElement> {
    terms: BTreeMap<Exponents, F>,
}

impl<F: FieldElement> BivariatePolynomial<F> {
    /// Нулевой многочлен.
    #[must_use]
    pub fn zero() -> Self {
        Self {
            terms: BTreeMap::new(),
        }
    }

    /// Создаёт многочлен, складывая коэффициенты одинаковых мономов.
    pub fn try_from_terms(
        terms: impl IntoIterator<Item = (Exponents, F)>,
    ) -> Result<Self, PolynomialError> {
        let mut combined = BTreeMap::new();
        for (exponents, coefficient) in terms {
            accumulate(&mut combined, exponents, coefficient);
        }
        Self::from_map(combined)
    }

    /// Возвращает `true`, если многочлен равен нулю.
    #[must_use]
    pub fn is_zero(&self) -> bool {
        self.terms.is_empty()
    }

    /// Возвращает коэффициент монома. Для отсутствующего монома возвращает нуль.
    #[must_use]
    pub fn coefficient(&self, exponents: Exponents) -> F {
        self.terms.get(&exponents).copied().unwrap_or_else(F::zero)
    }

    /// Перечисляет ненулевые члены в лексикографическом порядке показателей степеней.
    pub fn terms(&self) -> impl Iterator<Item = (Exponents, F)> + '_ {
        self.terms
            .iter()
            .map(|(&exponents, &coefficient)| (exponents, coefficient))
    }

    /// Возвращает старший член по весу `weights.0 * a + weights.1 * b`.
    ///
    /// При равных весах выбирает лексикографически больший моном.
    #[must_use]
    pub fn leading_term(&self, weights: Exponents) -> Option<(Exponents, F)> {
        self.terms().max_by_key(|&((a, b), _)| {
            u128::from(weights.0) * u128::from(a) + u128::from(weights.1) * u128::from(b)
        })
    }

    /// Вычисляет значение многочлена в точке `(x, y)`.
    #[must_use]
    pub fn evaluate(&self, x: F, y: F) -> F {
        self.terms().fold(F::zero(), |sum, ((a, b), coefficient)| {
            sum + coefficient * x.pow(a) * y.pow(b)
        })
    }

    /// Складывает два многочлена.
    pub fn try_add(&self, rhs: &Self) -> Result<Self, PolynomialError> {
        Self::try_from_terms(self.terms().chain(rhs.terms()))
    }

    /// Вычитает второй многочлен из первого.
    pub fn try_sub(&self, rhs: &Self) -> Result<Self, PolynomialError> {
        Self::try_from_terms(
            self.terms().chain(
                rhs.terms()
                    .map(|(exponents, coefficient)| (exponents, -coefficient)),
            ),
        )
    }

    /// Умножает многочлен на элемент поля.
    #[must_use]
    pub fn scale(&self, scalar: F) -> Self {
        if scalar.is_zero() {
            return Self::zero();
        }
        Self {
            terms: self
                .terms()
                .map(|(exponents, coefficient)| (exponents, scalar * coefficient))
                .collect(),
        }
    }

    /// Умножает два многочлена.
    pub fn try_mul(&self, rhs: &Self) -> Result<Self, PolynomialError> {
        let mut product = BTreeMap::new();
        for ((a, b), left) in self.terms() {
            for ((c, d), right) in rhs.terms() {
                let x = a.checked_add(c).ok_or(PolynomialError::ExponentOverflow)?;
                let y = b.checked_add(d).ok_or(PolynomialError::ExponentOverflow)?;
                accumulate(&mut product, (x, y), left * right);
            }
        }
        Self::from_map(product)
    }

    /// Приводит многочлен по соотношению `x^(q+1) = y^q + y`.
    ///
    /// Степень по `x` результата не превышает `q`. Если задан `max_y`,
    /// отбрасывает члены со степенью по `y` строго больше этой границы.
    pub fn reduce_hermitian(&self, q: u32, max_y: Option<u32>) -> Result<Self, PolynomialError> {
        let relation_degree = q
            .checked_add(1)
            .filter(|_| q >= 2)
            .ok_or(PolynomialError::InvalidCurveParameter)?;
        let mut pending = self.terms.clone();
        let mut reduced = BTreeMap::new();
        // Замена уменьшает степень по x и увеличивает степень по y.
        // Поэтому обработанные члены больше не появятся, а отсечение безопасно.
        while let Some(((a, b), coefficient)) = pending.pop_last() {
            if max_y.is_some_and(|limit| b > limit) {
                continue;
            }
            if a < relation_degree {
                reduced.insert((a, b), coefficient);
                continue;
            }
            for increment in [1, q] {
                let y = u64::from(b) + u64::from(increment);
                if max_y.is_some_and(|limit| y > u64::from(limit)) {
                    continue;
                }
                let y = u32::try_from(y).map_err(|_| PolynomialError::ExponentOverflow)?;
                accumulate(&mut pending, (a - relation_degree, y), coefficient);
            }
        }
        Self::from_map(reduced)
    }

    fn from_map(terms: BTreeMap<Exponents, F>) -> Result<Self, PolynomialError> {
        let max_terms = MAX_POLYNOMIAL_BYTES
            .checked_div(size_of::<F>())
            .unwrap_or(usize::MAX);
        if terms.len() > max_terms {
            return Err(PolynomialError::CoefficientLimitExceeded);
        }
        Ok(Self { terms })
    }
}

fn accumulate<F: FieldElement>(
    terms: &mut BTreeMap<Exponents, F>,
    exponents: Exponents,
    coefficient: F,
) {
    if coefficient.is_zero() {
        return;
    }
    match terms.entry(exponents) {
        Entry::Vacant(entry) => {
            entry.insert(coefficient);
        }
        Entry::Occupied(mut entry) => {
            let sum = *entry.get() + coefficient;
            if sum.is_zero() {
                entry.remove();
            } else {
                entry.insert(sum);
            }
        }
    }
}
