//! Построение эрмитова кода по параметру `m` и полю `F`.

use coding_core::MessageBytes;
use gf_linalg::{EnumerableField, Matrix, MAX_MATRIX_DIM};

use crate::{Exponents, HermiteError};

/// Настраивает эрмитов код по границе полюсного порядка `m`.
///
/// ```rust
/// use coding_core::{Encoder, NoopObserver};
/// use gf2m::Gf16;
/// use hermite_codes::HermiteConfigurator;
///
/// let mut code = HermiteConfigurator::new(51).build::<Gf16>()?;
/// let message = vec![Gf16::one(); code.message_len()];
/// let word = code.encode(message.as_slice(), &mut NoopObserver)?;
/// assert_eq!(word.0.len(), 64);
/// # Ok::<(), hermite_codes::HermiteError>(())
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HermiteConfigurator {
    m: u32,
}

/// Эрмитов код на аффинных точках кривой `x^(q+1) = y^q + y` над полем `F`.
#[derive(Debug)]
pub struct HermiteCode<F: EnumerableField> {
    q: u32,
    m: u32,
    m_dual: u32,
    points: Vec<(F, F)>,
    message_basis: Vec<Exponents>,
    check_basis: Vec<Exponents>,
    message_bytes: MessageBytes,
}

impl HermiteConfigurator {
    /// Задаёт границу полюсного порядка `m` для многочлена сообщения.
    #[must_use]
    pub fn new(m: u32) -> Self {
        Self { m }
    }

    /// Строит код над полем порядка `q^2`. Поле задаётся типом `F`.
    ///
    /// # Ошибки
    /// Возвращает ошибку, если порядок поля не имеет вида `q^2` при `q >= 2`, длина
    /// кодового слова превышает [`MAX_MATRIX_DIM`], перечисление элементов
    /// поля некорректно, `m` вне диапазона `2g - 1..q^3` или превышен предел
    /// размера сообщения. Здесь `g = q(q - 1)/2`.
    pub fn build<F: EnumerableField>(&self) -> Result<HermiteCode<F>, HermiteError> {
        let order = F::order();
        let q = (2_u32..)
            .take_while(|&q| {
                let q = q as usize;
                q <= MAX_MATRIX_DIM / q / q
            })
            .find(|&q| u128::from(q).pow(2) == order)
            .ok_or(HermiteError::UnsupportedFieldOrder { order })?;
        let n = q.pow(3);
        let genus = q * (q - 1) / 2;
        if !(2 * genus - 1..n).contains(&self.m) {
            return Err(HermiteError::InvalidPoleOrder {
                m: self.m,
                min: 2 * genus - 1,
                max_exclusive: n,
            });
        }

        let message_basis = basis(q, self.m);
        let m_dual = n + 2 * genus - 2 - self.m;
        let check_basis = basis(q, m_dual);
        let bits_per_symbol = (u128::BITS - (order - 1).leading_zeros()) as usize;
        let message_bytes = MessageBytes::from_bits(message_basis.len() * bits_per_symbol)?;

        Ok(HermiteCode {
            q,
            m: self.m,
            m_dual,
            points: affine_points(q, n as usize)?,
            message_basis,
            check_basis,
            message_bytes,
        })
    }
}

impl<F: EnumerableField> HermiteCode<F> {
    /// Возвращает `q`, квадратный корень из порядка поля.
    #[must_use]
    pub fn q(&self) -> u32 {
        self.q
    }

    /// Возвращает границу полюсного порядка `m`.
    #[must_use]
    pub fn m(&self) -> u32 {
        self.m
    }

    /// Возвращает число символов сообщения.
    #[must_use]
    pub fn message_len(&self) -> usize {
        self.message_basis.len()
    }

    /// Возвращает длину сообщения при упаковке индексов элементов поля
    /// по `ceil(log2(q^2))` бит на символ с округлением до целого байта.
    #[must_use]
    pub fn message_bytes(&self) -> MessageBytes {
        self.message_bytes
    }

    /// Возвращает число символов кодового слова.
    #[must_use]
    pub fn codeword_len(&self) -> usize {
        self.points.len()
    }

    /// Возвращает проектное минимальное расстояние `n - m`.
    #[must_use]
    pub fn designed_distance(&self) -> usize {
        self.codeword_len() - self.m as usize
    }

    /// Возвращает точки в порядке координат кодового слова.
    ///
    /// Точки упорядочены по индексам элементов поля сначала по `x`,
    /// затем по `y`. Первая точка — `(0, 0)`.
    #[must_use]
    pub fn points(&self) -> &[(F, F)] {
        &self.points
    }

    /// Возвращает мономы сообщения в порядке возрастания полюсного порядка.
    #[must_use]
    pub fn message_basis(&self) -> &[Exponents] {
        &self.message_basis
    }

    /// Возвращает мономы двойственного кода в порядке строк матрицы `H`.
    #[must_use]
    pub fn check_basis(&self) -> &[Exponents] {
        &self.check_basis
    }

    pub(crate) fn dual_order(&self) -> u32 {
        self.m_dual
    }

    /// Строит проверочную матрицу `H` по базису двойственного кода.
    ///
    /// Столбцы соответствуют [`Self::points`], строки — [`Self::check_basis`].
    pub fn parity_check_matrix(&self) -> Result<Matrix<F>, HermiteError> {
        let data = self
            .check_basis
            .iter()
            .flat_map(|&(a, b)| self.points.iter().map(move |&(x, y)| x.pow(a) * y.pow(b)))
            .collect();
        Ok(Matrix::try_new(
            self.check_basis.len(),
            self.codeword_len(),
            data,
        )?)
    }
}

pub(crate) fn basis(q: u32, bound: u32) -> Vec<Exponents> {
    let mut terms = Vec::new();
    for a in 0..=q.min(bound / q) {
        for b in 0..=(bound - q * a) / (q + 1) {
            terms.push((a, b));
        }
    }
    terms.sort_unstable_by_key(|&exponents| pole_order(q, exponents));
    terms
}

pub(crate) fn pole_order(q: u32, (a, b): Exponents) -> u32 {
    q * a + (q + 1) * b
}

pub(crate) fn validate_symbols<F: EnumerableField>(symbols: &[F]) -> Result<(), HermiteError> {
    for (index, &symbol) in symbols.iter().enumerate() {
        if F::from_index(symbol.to_index()) != Some(symbol) {
            return Err(HermiteError::InvalidFieldElement { index });
        }
    }
    Ok(())
}

fn affine_points<F: EnumerableField>(q: u32, n: usize) -> Result<Vec<(F, F)>, HermiteError> {
    let elements = (0..u64::from(q).pow(2))
        .map(|index| {
            F::from_index(index)
                .filter(|&element| element.to_index() == index)
                .map(|y| (y, y.pow(q) + y))
                .ok_or(HermiteError::InvalidFieldEnumeration)
        })
        .collect::<Result<Vec<_>, _>>()?;

    let mut points = Vec::with_capacity(n);
    for &(x, _) in &elements {
        let start = points.len();
        let norm = x.pow(q + 1);
        for &(y, trace) in &elements {
            if norm == trace {
                points.push((x, y));
            }
        }
        if points.len() - start != q as usize {
            return Err(HermiteError::InvalidFieldEnumeration);
        }
    }
    if points.first() != Some(&(F::zero(), F::zero())) {
        return Err(HermiteError::InvalidFieldEnumeration);
    }
    Ok(points)
}
