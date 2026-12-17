//! Синдромное декодирование эрмитовых кодов.

use core::convert::Infallible;

use coding_core::{Candidate, Codeword, DecodeOutcome, Decoder, Message, Observer};
use gf_linalg::{EnumerableField, Matrix, Vector};

use crate::configurator::validate_symbols;
use crate::interpolation::recover_message;
use crate::key_equation::{find_combination, find_locator};
use crate::{HermiteCode, HermiteError};

/// Восстановленное сообщение, исправленное слово и позиции исправлений.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecodeResult<F> {
    /// Коэффициенты в порядке [`HermiteCode::message_basis`].
    pub message: Message<Vec<F>>,
    /// Слово в порядке [`HermiteCode::points`].
    pub word: Codeword<Vec<F>>,
    /// Изменённые позиции в порядке возрастания, начиная с нуля.
    pub corrected_positions: Vec<usize>,
}

impl<F> DecodeResult<F> {
    /// Возвращает число изменённых символов.
    #[must_use]
    pub fn corrected_symbols(&self) -> usize {
        self.corrected_positions.len()
    }
}

/// Проверка чётности исправленного слова.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DecodeChecks<F> {
    /// Синдром исправленного слова в порядке [`HermiteCode::check_basis`].
    pub syndrome: Vec<F>,
}

/// Причина завершения декодирования без кандидата.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DecodeStopReason {
    /// В пределах радиуса декодирования исправление не найдено.
    NoCorrectionWithinRadius,
}

/// Событие синхронного наблюдения за попыткой декодирования.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DecodeEvent {
    /// Синдром принятого слова вычислен.
    Started {
        /// Число ненулевых компонент исходного синдрома.
        unsatisfied_checks: usize,
        /// Максимальное число исправлений в слове.
        radius: usize,
    },
    /// Попытка декодирования завершена.
    Finished {
        /// Число исправлений у кандидата, если кандидат найден.
        corrected_symbols: Option<usize>,
    },
}

/// Исход декодирования полного слова эрмитова кода.
pub type HermiteDecodeOutcome<F> =
    DecodeOutcome<DecodeResult<F>, DecodeChecks<F>, Infallible, DecodeStopReason>;

impl<F: EnumerableField> HermiteCode<F> {
    /// Возвращает радиус декодирования `floor((n - m - 1) / 2)`.
    #[must_use]
    pub fn correction_radius(&self) -> usize {
        (self.designed_distance() - 1) / 2
    }
}

/// Декодирует один блок в пределах [`HermiteCode::correction_radius`].
///
/// Кандидат возвращается после проверки нулевого синдрома. При неверной
/// длине или некорректном символе возвращается ошибка без событий.
/// Поиск перебирает допустимые линейные комбинации решений ключевого
/// уравнения, поэтому его стоимость может расти с размерностью этого
/// пространства.
impl<'a, F: EnumerableField> Decoder<&'a [F]> for HermiteCode<F> {
    type Value = DecodeResult<F>;
    type Checks = DecodeChecks<F>;
    type NeedMore = Infallible;
    type StopReason = DecodeStopReason;
    type Error = HermiteError;
    type Event = DecodeEvent;

    fn decode(
        &mut self,
        received: &'a [F],
        observer: &mut dyn Observer<DecodeEvent>,
    ) -> Result<HermiteDecodeOutcome<F>, Self::Error> {
        if received.len() != self.codeword_len() {
            return Err(HermiteError::WordLengthMismatch {
                expected: self.codeword_len(),
                actual: received.len(),
            });
        }
        validate_symbols(received)?;
        let checks = self.parity_check_matrix()?;
        let incoming = Vector::new(received.to_vec());
        let syndrome = checks.try_mul_vector(&incoming)?;
        let unsatisfied_checks = syndrome
            .as_slice()
            .iter()
            .filter(|&&value| !value.is_zero())
            .count();
        let radius = self.correction_radius();
        observer.on_event(&DecodeEvent::Started {
            unsatisfied_checks,
            radius,
        });

        let errors = if unsatisfied_checks == 0 {
            Some(Vec::new())
        } else {
            find_locator(
                self,
                syndrome.as_slice(),
                radius,
                |degree_index, locator| {
                    let zero_positions: Vec<_> = self
                        .points()
                        .iter()
                        .enumerate()
                        .filter_map(|(position, &(x, y))| {
                            locator.evaluate(x, y).is_zero().then_some(position)
                        })
                        .collect();
                    if zero_positions.is_empty() || zero_positions.len() < degree_index {
                        return Ok(None);
                    }
                    recover_errors(&checks, &syndrome, &zero_positions, radius)
                },
            )?
        };
        let Some(errors) = errors else {
            observer.on_event(&DecodeEvent::Finished {
                corrected_symbols: None,
            });
            return Ok(DecodeOutcome::Stopped(
                DecodeStopReason::NoCorrectionWithinRadius,
            ));
        };

        let mut word = received.to_vec();
        for &(position, magnitude) in &errors {
            word[position] = word[position] - magnitude;
        }
        let corrected_syndrome = if errors.is_empty() {
            syndrome.as_slice().to_vec()
        } else {
            checks
                .try_mul_vector(&Vector::new(word.clone()))?
                .as_slice()
                .to_vec()
        };
        if corrected_syndrome.iter().any(|&value| !value.is_zero()) {
            observer.on_event(&DecodeEvent::Finished {
                corrected_symbols: None,
            });
            return Ok(DecodeOutcome::Stopped(
                DecodeStopReason::NoCorrectionWithinRadius,
            ));
        }
        let message = recover_message(self, &word)?;
        observer.on_event(&DecodeEvent::Finished {
            corrected_symbols: Some(errors.len()),
        });
        Ok(DecodeOutcome::Candidate(Candidate {
            value: DecodeResult {
                message: Message(message),
                word: Codeword(word),
                corrected_positions: errors.into_iter().map(|(position, _)| position).collect(),
            },
            checks: DecodeChecks {
                syndrome: corrected_syndrome,
            },
        }))
    }
}

fn recover_errors<F: EnumerableField>(
    checks: &Matrix<F>,
    syndrome: &Vector<F>,
    positions: &[usize],
    radius: usize,
) -> Result<Option<Vec<(usize, F)>>, HermiteError> {
    // H_Z e = s даёт значения ошибок во всех нулях локатора, включая (0, 0).
    // Лишним нулям локатора могут соответствовать нулевые значения ошибок.
    let data = checks
        .as_slice()
        .chunks_exact(checks.cols())
        .zip(syndrome.as_slice())
        .flat_map(|(row, &value)| {
            positions
                .iter()
                .map(move |&position| row[position])
                .chain(std::iter::once(value))
        })
        .collect();
    let syndrome_column = positions.len();
    let reduced = Matrix::try_new(checks.rows(), syndrome_column + 1, data)?.rref();
    let pivots = reduced.pivot_columns();
    if pivots.last() == Some(&syndrome_column) {
        return Ok(None);
    }

    // При зависимых столбцах нужно найти решение с допустимым числом ошибок.
    let free_columns: Vec<_> = (0..syndrome_column)
        .filter(|column| pivots.binary_search(column).is_err())
        .collect();
    let rows = reduced
        .matrix()
        .as_slice()
        .chunks_exact(syndrome_column + 1);
    find_combination(free_columns.len(), |coefficients: &[F]| {
        let mut magnitudes = vec![F::zero(); positions.len()];
        for (&column, &value) in free_columns.iter().zip(coefficients) {
            magnitudes[column] = value;
        }
        for (&pivot, row) in pivots.iter().zip(rows.clone()) {
            magnitudes[pivot] = free_columns
                .iter()
                .zip(coefficients)
                .fold(row[syndrome_column], |value, (&column, &coefficient)| {
                    value - row[column] * coefficient
                });
        }
        let errors: Vec<_> = positions
            .iter()
            .copied()
            .zip(magnitudes)
            .filter(|&(_, magnitude)| !magnitude.is_zero())
            .collect();
        Ok((errors.len() <= radius).then_some(errors))
    })
}
